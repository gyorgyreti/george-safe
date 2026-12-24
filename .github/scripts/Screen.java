import android.app.UiAutomation;
import android.graphics.Point;
import android.view.accessibility.AccessibilityNodeInfo;
import java.io.BufferedReader;
import java.io.File;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.util.concurrent.TimeoutException;

/**
 * Tells android-trial.py what is on the phone's screen, as "uiautomator dump" does and with that program's own classes, but
 * it keeps running: starting that one again for every look took over two seconds. It gets a line with the milliseconds the
 * screen has to be calm before the look, and answers with a line with the length of the XML, then the XML.
 */
public class Screen {
    public static void main(String[] args) throws Exception {
        Class<?> wrapper = Class.forName("com.android.uiautomator.core.UiAutomationShellWrapper");
        Object w = wrapper.getConstructor().newInstance();
        wrapper.getMethod("connect").invoke(w);
        wrapper.getMethod("setCompressedLayoutHierarchy", boolean.class).invoke(w, false);
        UiAutomation ui = (UiAutomation) wrapper.getMethod("getUiAutomation").invoke(w);
        Method dump = Class.forName("com.android.uiautomator.core.AccessibilityNodeInfoDumper")
            .getMethod("dumpWindowToFile", AccessibilityNodeInfo.class, File.class, int.class, int.class, int.class);
        Class<?> displays = Class.forName("android.hardware.display.DisplayManagerGlobal");
        Object all = displays.getMethod("getInstance").invoke(null);
        File file = new File("/data/local/tmp/screen.xml");
        PrintStream out = System.out;
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        for (String line; (line = in.readLine()) != null; ) {
            byte[] xml = {};
            try {
                ui.waitForIdle(Integer.parseInt(line.trim()), 10000);
            } catch (TimeoutException e) {
                // It never calms down: what is there now is told all the same.
            }
            ui.clearCache();
            AccessibilityNodeInfo root = ui.getRootInActiveWindow();
            if (root != null) {
                android.view.Display d = (android.view.Display) displays.getMethod("getRealDisplay", int.class).invoke(all, 0);
                Point size = new Point();
                d.getRealSize(size);
                file.delete();
                dump.invoke(null, root, file, d.getRotation(), size.x, size.y);
                if (file.exists()) xml = Files.readAllBytes(file.toPath());
            }
            out.println(xml.length);
            out.write(xml, 0, xml.length);
            out.flush();
        }
        System.exit(0);
    }
}
