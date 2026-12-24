//! The Perecix Safe bridge: Chrome starts this small program when the extension connects
//! (native messaging). The bridge connects to the Perecix Safe app running on the computer over a
//! local channel only the user can reach (a named pipe on Windows, a Unix socket elsewhere),
//! and forwards the messages line by line. It stores nothing and has no access to the vault.
//!
//! If the app is not running, it starts it on the "launch" request (the app is next to the bridge).

use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

type Out = Arc<Mutex<io::Stdout>>;

/// A message to Chrome: 4 bytes of length (native byte order) + JSON.
fn send(out: &Out, v: &Value) {
    let bytes = serde_json::to_vec(v).unwrap_or_default();
    let mut o = out.lock().unwrap();
    let _ = o.write_all(&(bytes.len() as u32).to_ne_bytes());
    let _ = o.write_all(&bytes);
    let _ = o.flush();
}

fn read_msg(inp: &mut impl Read) -> Option<Value> {
    let mut len = [0u8; 4];
    inp.read_exact(&mut len).ok()?;
    let n = u32::from_ne_bytes(len) as usize;
    if n > 4 * 1024 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; n];
    inp.read_exact(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}

#[cfg(windows)]
mod conn {
    //! On Windows the pipe has to be handled in overlapped (asynchronous) mode: on a synchronous
    //! file handle a pending read blocks a write coming from another thread, so after the first
    //! answer the bridge could not forward anything to the app any more.
    use std::io::{self, Read, Write};
    use std::sync::OnceLock;

    use tokio::io::{AsyncReadExt, AsyncWriteExt, ReadHalf, WriteHalf};
    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
    use tokio::runtime::Runtime;

    fn rt() -> &'static Runtime {
        static RT: OnceLock<Runtime> = OnceLock::new();
        RT.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_io().build().expect("tokio"))
    }

    pub struct Reader(ReadHalf<NamedPipeClient>);
    pub struct Writer(WriteHalf<NamedPipeClient>);

    impl Read for Reader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            rt().block_on(self.0.read(buf))
        }
    }

    impl Write for Writer {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            rt().block_on(self.0.write(buf))
        }
        fn flush(&mut self) -> io::Result<()> {
            rt().block_on(self.0.flush())
        }
    }

    pub fn endpoint() -> String {
        let user: String = std::env::var("USERNAME").unwrap_or_default().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        format!(r"\\.\pipe\george-safe-bridge-{user}")
    }

    pub fn connect() -> io::Result<(Reader, Writer)> {
        let _g = rt().enter();
        let c = ClientOptions::new().open(endpoint())?;
        let (r, w) = tokio::io::split(c);
        Ok((Reader(r), Writer(w)))
    }
}

#[cfg(unix)]
mod conn {
    use std::io;
    use std::os::unix::net::UnixStream;
    use std::path::PathBuf;

    pub type Reader = UnixStream;
    pub type Writer = UnixStream;

    pub fn data_dir() -> PathBuf {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        if cfg!(target_os = "macos") {
            home.join("Library/Application Support/George Safe")
        } else {
            std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share")).join("George Safe")
        }
    }

    pub fn connect() -> io::Result<(Reader, Writer)> {
        let s = UnixStream::connect(data_dir().join("bridge.sock"))?;
        let w = s.try_clone()?;
        Ok((s, w))
    }
}

/// Starts the app (it is next to the bridge). Closing Chrome must not take it along.
fn launch_app() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().ok_or_else(|| io::Error::other("there is no folder"))?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        let app = dir.join("george-safe.exe");
        let base = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP;
        let mut cmd = std::process::Command::new(&app);
        cmd.arg("--from-browser").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        if cmd.creation_flags(base | CREATE_BREAKAWAY_FROM_JOB).spawn().is_ok() {
            return Ok(());
        }
        // If Chrome does not let it break away from its job, Explorer starts it.
        std::process::Command::new("explorer.exe").arg(&app).creation_flags(base).spawn()?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        // …/Perecix Safe.app/Contents/MacOS/george-safe-bridge → …/Perecix Safe.app
        let bundle = dir.parent().and_then(|p| p.parent()).ok_or_else(|| io::Error::other("there is no application bundle"))?;
        std::process::Command::new("open").arg(bundle).arg("--args").arg("--from-browser").spawn()?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use std::os::unix::process::CommandExt;
        std::process::Command::new(dir.join("george-safe")).arg("--from-browser").process_group(0).spawn()?;
        Ok(())
    }
}

/// Forwards the app's answers and events to Chrome while the connection is alive.
fn spawn_reader(r: conn::Reader, out: Out, alive: Arc<Mutex<Option<conn::Writer>>>) {
    std::thread::spawn(move || {
        let reader = BufReader::new(r);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                send(&out, &v);
            }
        }
        *alive.lock().unwrap() = None;
        send(&out, &json!({ "event": "disconnected" }));
    });
}

fn try_connect(out: &Out, writer: &Arc<Mutex<Option<conn::Writer>>>) -> bool {
    if writer.lock().unwrap().is_some() {
        return true;
    }
    match conn::connect() {
        Ok((r, w)) => {
            *writer.lock().unwrap() = Some(w);
            spawn_reader(r, out.clone(), writer.clone());
            true
        }
        Err(_) => false,
    }
}

fn forward(writer: &Arc<Mutex<Option<conn::Writer>>>, msg: &Value) -> bool {
    let mut g = writer.lock().unwrap();
    let Some(w) = g.as_mut() else { return false };
    let mut line = serde_json::to_vec(msg).unwrap_or_default();
    line.push(b'\n');
    if w.write_all(&line).and_then(|_| w.flush()).is_err() {
        *g = None;
        return false;
    }
    true
}

fn main() {
    // Chrome's first argument is the address of the calling extension (chrome-extension://…/).
    let origin = std::env::args().nth(1).unwrap_or_default();
    let out: Out = Arc::new(Mutex::new(io::stdout()));
    let writer: Arc<Mutex<Option<conn::Writer>>> = Arc::new(Mutex::new(None));
    let mut stdin = io::stdin().lock();

    while let Some(mut msg) = read_msg(&mut stdin) {
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        let kind = msg.get("type").and_then(Value::as_str).unwrap_or("").to_string();
        if let Some(o) = msg.as_object_mut() {
            o.insert("origin".into(), Value::String(origin.clone()));
        }

        if kind == "launch" {
            // The bridge does not know the app's language, the extension tells it.
            let en = msg.get("lang").and_then(Value::as_str) == Some("en");
            if try_connect(&out, &writer) {
                send(&out, &json!({ "id": id, "ok": true, "already": true }));
                continue;
            }
            if let Err(e) = launch_app() {
                send(&out, &json!({ "id": id, "error": if en { format!("Can't start the app: {e}") } else { format!("Az app nem indítható: {e}") } }));
                continue;
            }
            let start = Instant::now();
            let mut ok = false;
            while start.elapsed() < Duration::from_secs(25) {
                std::thread::sleep(Duration::from_millis(300));
                if try_connect(&out, &writer) {
                    ok = true;
                    break;
                }
            }
            if ok {
                send(&out, &json!({ "id": id, "ok": true }));
            } else {
                send(&out, &json!({ "id": id, "error": if en { "The app has started but does not respond. Is the browser extension turned on in its settings?" } else { "Az app elindult, de nem válaszol. Be van kapcsolva a böngészőbővítmény a beállításokban?" } }));
            }
            continue;
        }

        let sent = (try_connect(&out, &writer) && forward(&writer, &msg)) || (try_connect(&out, &writer) && forward(&writer, &msg));
        if !sent {
            send(&out, &json!({ "id": id, "error": "not_running" }));
        }
    }
}
