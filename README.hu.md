# Perecix Safe

[In English](README.md)

Mindig kéznél lévő jelszókezelő Windowsra, macOS-re és Androidra.
A képernyő szélén egy kis fül ül: ha ráviszed az egeret, kinyílik a jelszavak listája, mindegyik
mellett egy másolás gombbal; ha elviszed az egeret, bezárul. A szerkesztés és a beállítások egy
külön ablakban vannak. Az adatok titkosítva, a saját Google Drive-od rejtett mappáján keresztül
szinkronizálódnak a gépeid között.

A program korábbi neve George Safe volt; a meglévő telepítések a beépített frissítővel állnak át (lásd
*Ami a régi nevén maradt*).

- `crates/vault-core` – a mag: titkosítás, adatmodell, összefésülés, generátor, TOTP, ellenőrzés (Rust, tesztekkel)
- `app/src-tauri` – az asztali alkalmazás (Tauri 2): fül, panel, szerkesztő ablak, tálcaikon, szinkron
- `app/src` – a felület (Svelte + TypeScript), ugyanez fut az androidos appban is
- [perecix-common](https://github.com/gyorgyreti/perecix-common) – ami a Perecix appokban közös (a fülek egymás mellé állása, a
  fül kinézete, a logó, a színek), az külön tárhelyen van
- `.github/workflows` – a GitHub ezekkel építi a telepítőket

## Telepítés

### Windows

1. A tároló **Releases** oldalán (https://github.com/gyorgyreti/perecix-safe/releases/latest) töltsd le a
   `Perecix Safe_…_x64-setup.exe`-t, és indítsd el. A program nincs aláírva, ezért a Windows
   (SmartScreen) elsőre figyelmeztet: **További információ → Futtatás mindenképp**.
3. Rendszergazdai jog nem kell: a saját felhasználód mappájába települ (`%LOCALAPPDATA%\Perecix Safe`; ha korábban George Safe néven volt telepítve, a régi mappájában marad).

Az adatok helye: `%APPDATA%\George Safe` (a széf: `vault.gsafe`, előző változata: `vault.gsafe.bak`,
gépenkénti beállítások: `settings.json`). **Frissítés:** a program magától keres frissítést (indításkor és 6 óránként); ha van, a szerkesztő
tetején megjelenik egy sáv: **Frissítés most** – a meglévőre települ, eltávolító nélkül, majd újraindul, és feloldva folytatódik (nem kér újra mesterjelszót: a széfkulcs a telepítés idejére, legfeljebb 5 percre a rendszer kulcstárába kerül).
A frissítés aláírt: a program csak a saját aláírókulccsal készült frissítést fogadja el.
**Eltávolítás:** Gépházban az alkalmazások között; a széf mappája megmarad, azt kézzel törölheted.

### macOS (Apple Silicon és Intel)

1. A **Releases** oldalról töltsd le a `.dmg`-t.
2. Nyisd meg a `.dmg`-t, és húzd a **Perecix Safe**-et az **Applications** mappára.
3. **Első indítás:** a program nincs Apple-tanúsítvánnyal aláírva. Kattints duplán → **Kész**, majd
   **Rendszerbeállítások → Adatvédelem és biztonság** → „A Perecix Safe használata le lett tiltva…” →
   **Megnyitás mindenképp**. Ezt csak egyszer kell.
4. A program a menüsorban fut (Dock-ikon nincs). Az adatok helye: `~/Library/Application Support/George Safe`.

### Android

1. A telefonon nyisd meg a **Releases** oldalt, és töltsd le a `perecix-safe-<verzió>.apk`-t.
2. Nyisd meg a letöltött fájlt. Ha a telefon kéri, engedélyezd a böngészőnek az „ismeretlen
   alkalmazások telepítését”.
3. Első indításkor új széfet hozhatsz létre, vagy a **Beállítások › Szinkron** oldalon bejelentkezel
   a Google-fiókodba, és a gépeiden lévő széf töltődik le.
4. **Lebegő lakat:** alapból be van kapcsolva, az app egyszer elkéri hozzá a más alkalmazások fölötti megjelenítés
   engedélyét. (Ha a telefon nem hagyja bekapcsolni: Beállítások › Alkalmazások › Perecix Safe › ⋮ › Korlátozott
   beállítások engedélyezése.) A lakat akkor látszik, amikor a Perecix Safe a háttérben van, a telefon újraindítása után
   is. Koppintásra egy kis ablak nyílik az éppen használt alkalmazás fölött, csak a fülre tett bejegyzésekkel; a zárolt
   széf előbb az ujjlenyomatot vagy a mesterjelszót kéri. Egy bejegyzésre koppintva a jelszava a vágólapra kerül, és az
   ablak bezárul; a felső nyíl magát a Perecix Safe-et nyitja meg. Az ablak képernyőképen nem látszik. A lakat húzással
   áthelyezhető; az alul megjelenő X-re húzva eltűnik a Perecix Safe következő megnyitásáig. Hosszan nyomva kikapcsol; a
   kapcsolója a Beállítások › Általános alatt van.
5. **Ujjlenyomatos feloldás:** a mesterjelszó beírása után az app magától felajánlja; később Beállítások › Biztonság ›
   Gyors feloldás.
6. Új verziónál az app jelez; a „Letöltés” után az új APK a régire települ, az adatok megmaradnak.

## Nyelv

A program magyarul és angolul tud: magyar rendszeren magyarul, minden máson angolul indul. Átváltani a
**Beállítások › Általános › Nyelv** alatt lehet, ez gépenként külön beállítás. Ahol a 0.8.0 előtt már használták, ott
magyar marad. A böngészőbővítmény az app nyelvét követi, a telepítő a Windowsét.

Fejlesztéskor minden felhasználói szöveg a két nyelven egymás mellett áll a kódban: `tr!`/`trf!` a Rustban
(`crates/vault-core/src/lang.rs`), `tr('Hungarian', 'English')` a felületen (`app/src/lib/i18n.ts`) és a bővítményben.

## Használat

**Első indítás:** új széf létrehozása mesterjelszóval, vagy – ha egy másik gépeden már használod –
a meglévő széf letöltése a Google-fiókodból. Feloldás után érdemes **helyreállító kulcsot** készíteni
(Beállítások › Biztonság): ha a mesterjelszót elfelejted, csak ezzel oldható fel a széf.

**A fül:** egeret rá → azonnal kinyílik a panel; egér el a fülről és a panelről → 100 ms után bezárul.
Kattintás a fülre: nyit vagy zár. A panel rögzítő gombjával nyitva tartható.
Fogd meg és húzd: bármelyik monitor bal, jobb, felső vagy alsó szélére teheted, és pontosan ott marad, ahol húzás közben
látod; a helye gépenként mentődik. A többi Perecix app füle közben helyet ad neki (amelyiket csak arrébb tolta, az visszarugózik a helyére), és ez is helyet ad azoknak (az appok csak a fülük helyét osztják meg egymással). Jobb klikk a fülön: szerkesztő, zárolás, beállítások, fül elrejtése. Ha elveszett, a szerkesztő **Hol a fül?** gombja (vagy a tálcaikon menüje) megmutatja és felvillantja. A Beállításokban
kattintásra nyitás is választható.

**A panel:** keresés gépelés közben; a zöld másolás ikon a jelszót másolja (pipára vált); a név alatti
szürke felhasználónévre kattintva a felhasználónév másolódik; a hatjegyű szám a 2FA-kód (kattintásra
másolódik). Billentyűzettel: ↑/↓ választ, Enter másolja a jelszót, Esc bezár. Zárolva a nevek
látszanak, a másolás csak feloldás után működik; a panelen is feloldható.

**A szerkesztő:** bejegyzések felvétele, szerkesztése (felhasználónév, jelszó, több webcím, 2FA-kulcs,
megjegyzés, egyedi és rejtett mezők, címkék, lejárati dátum, szín), kedvencek, „A fülön látszik”
jelölés (új bejegyzésnél alapból be van kapcsolva); A fülön nézetben húzással állítható a sorrend.
Törlés megerősítéssel (végleges, és minden szinkronizált gépről eltűnik), jelszóelőzmények,
jelszógenerátor (karakteres és jelmondatos), biztonsági ellenőrzés (gyenge, ismételt, régi, lejárt
jelszavak, és kiszivárgás-ellenőrzés a Have I Been Pwned alapján), titkosított mentés és CSV-export.

**Import** (Beállítások › Import): KeePass és KeePassXC adatbázis (.kdbx, a jelszavával) vagy CSV, Bitwarden
(titkosítatlan JSON vagy CSV), 1Password (CSV), Chrome, Edge, Firefox és LastPass (CSV). A formátumot a program
ismeri fel; előnézet után importál, a már meglévő (azonos nevű, felhasználónevű és jelszavú) bejegyzéseket
kihagyja. A mappák és csoportok címkék lesznek; az importált bejegyzések nem kerülnek a fülre.

**Gyors feloldás** (Beállítások › Biztonság): Windows Hellóval (PIN, ujjlenyomat, arc) vagy Touch ID-val,
gépenként bekapcsolva. Windowson a széfkulcsot a Windows Hello TPM-ben tartott kulcsával aláírt kihívásból
származtatott kulcs zárja le; macOS-en a kulcskarikában van, és csak Touch ID után olvassa ki a program.
A mesterjelszót így is kéri a beállított időnként (alapból 14 naponta); ha a mesterjelszó megváltozik,
a gyors feloldást újra be kell kapcsolni. A kérés magától az ablak megnyitásakor jön elő; zárolás után a széf zárva
marad, amíg te nem kéred a feloldást, vagy újra meg nem nyitod az ablakot.

**Chrome-bővítmény** (Beállítások › Böngésző): a megadott oldalakon kitölti a belépőmezőket, kérésre be is
lép, és felajánlja az új vagy megváltozott jelszavak mentését. Saját adatot nem tárol, mindent a futó apptól
kér (a Chrome natív üzenetküldésével, a `george-safe-bridge` hídon át), ezért az appnak futnia kell; ha nem
fut, a bővítmény egy gombnyomással elindítja. Telepítés: a Böngésző oldalon kapcsold be, majd a
`chrome://extensions` oldalon (Fejlesztői mód) töltsd be kicsomagoltként a megadott mappát, és engedélyezd a
párosítást az appban. Az app frissítésekor a bővítmény is frissül.

- Webcímenként egyezési mód: **Domain** (a domain minden oldala; aldomainen csak kattintásra tölt ki),
  **URL** (ez a cím, a `?` és `#` utáni rész bármi lehet; mélyebb címhez külön szabály kell), **Teljes egyezés**.
  A gépnév mindig pontosan egyezik, ezért a hasonló nevű adathalász oldalakon semmi nem történik.
- Bejegyzésenként **Automatikus kitöltés** (betöltéskor kitölt) és **Automatikus belépés** (el is küldi az
  űrlapot; ha egy percen belül ugyanaz a belépőoldal jön vissza, nem próbálkozik újra).
- Felugró ablak a fókuszba kerülő belépőmezőnél, jelszógenerálás regisztrációs mezőben, többlépcsős
  belépés és 2FA-kód kitöltése, a bővítmény ikonján az oldalra illő bejegyzések száma, kizárt oldalak.
- A bővítmény a listához csak megnevezést és felhasználónevet kap; jelszót csak kitöltéskor, csak az oldalra
  illő bejegyzésre, és az egyezést az app is ellenőrzi.

**Kulcsok:** új bejegyzésnél a *Jelszó* mellett a *Kulcsok* típus is választható, aláíró kulcsokhoz, tokenekhez
és más titkokhoz. Saját listájuk van; a *Jelszavak* között nem látszanak, de az ottani keresés a kulcsokat is
megtalálja. A kedvencek és a címkék mindkét típust mutatják, a kulcsokat a végén, külön cím alatt.

- Kulcs-érték párok; az érték több soros is lehet (legfeljebb 64 KB), vagy egy fájl (legfeljebb 256 KB, például
  Android keystore). Együtt legfeljebb 3 MB, mert a széf minden változáskor egyben töltődik fel.
- A kulcs neve és értéke külön-külön másolható. Az érték másolásakor a szöveges fájl szövege, a bináris fájl base64 alakja kerül a vágólapra; a **Fájlba…** gomb az eredeti
  bájtokat menti ki, titkosítatlanul.
- A lecserélt és törölt értékek a *Korábbi értékek* között maradnak (bejegyzésenként legfeljebb 20).
- Nem kerül a fülre, a böngészőbővítménybe és a CSV-exportba.
- A típust nem ismerő régebbi verzió (0.8.2-ig) sima bejegyzésnek mutatja, rejtett mezőkkel. Ott ne szerkeszd: a
  több soros érték sortörései elveszhetnek.

**Tálcaikon** (Windowson az óra mellett, macOS-en a menüsorban): kattintás – szerkesztő; jobb klikk –
panel, zárolás, fül megjelenítése/elrejtése, fül helyének visszaállítása, kilépés. Az ablak bezárásakor a
program a háttérben fut tovább.

## Biztonság

- Kulcsszármaztatás: **Argon2id** (64 MiB, 3 kör), a széfkulcsot (256 bit) a mesterjelszóból származtatott
  kulcs zárja le; a tartalom **XChaCha20-Poly1305** hitelesített titkosítással védett, minden mentéskor új
  nonce-szal. A fejléc és a burkolt kulcsok a széf azonosítójához kötöttek.
- A mesterjelszó és a visszafejtett adatok soha nem hagyják el a gépet; a Google csak titkosított fájlt lát.
- A felület csak azt kapja meg, amit éppen mutat: a listákban nincs jelszó.
- A felület és a program között nincs helyi webszerver (a PostIt-tel ellentétben): bármely helyi program
  vagy weboldal megszólíthatna egy 127.0.0.1-es szervert, ez jelszókezelőnél túl nagy kockázat.
- Beállítható (Beállítások › Biztonság), hogy a fül, a panel és a szerkesztő **ne látszódjon képernyőmegosztáskor**, képernyőképen és távoli elérésnél (pl. TeamViewer). Alapból ki van kapcsolva, hogy távoli eléréssel is használható legyen.
- A másolt jelszó **nem kerül a Windows vágólap-előzményeibe** és a felhős vágólapra, macOS-en a
  vágólapkezelők sem mentik (bizonyos eszközökön ez eltérhet). Alapból nem törlődik; a Beállítások › Biztonság
  alatt beállítható, hogy pl. 15 másodperc múlva törlődjön (csak ha még az van a vágólapon).
- **Automatikus zárolás:** 5 perc tétlenség, a képernyő zárolása és alvás után.
- A fülön lévő bejegyzések **neve** titkosítatlanul is mentődik (`tab-names.json`), hogy a zárolt panel is
  mutathassa őket – jelszó, felhasználónév és egyéb adat nincs benne.

## Szinkron Google-fiókkal

A PostIt-tel azonos módon: a széf a Google Drive **rejtett alkalmazásmappájába** kerül (`vault.gsafe`,
`drive.appdata` jogosultság), amelyet a Drive felületén nem látsz, és a program semmi mást nem lát a
Drive-odból. A Google-bejelentkezés a rendszer kulcstárában (Windows Hitelesítőadat-kezelő, macOS
kulcskarika) tárolódik. Helyi módosítás után kb. 1 másodpercen belül feltölt, és 10 másodpercenként
megnézi a Drive-ot. Ütközésnél bejegyzésenként a később módosított változat nyer, a másik jelszava a
jelszóelőzményekbe kerül; a törlés is szinkronizálódik. A mesterjelszó-csere is átmegy: a többi gépen a
következő feloldáskor már az új mesterjelszó kell. A fül helye és a gépenkénti beállítások nem
szinkronizálódnak.

A Google-kliens a telepítőbe a tároló **GOOGLE_CLIENT_JSON** titkos beállításából kerül (tároló →
*Settings → Secrets and variables → Actions*; értéke a `google_client.json` teljes tartalma – ugyanaz,
mint a PostIt-nél). Ha ez hiányzik, a programban a **google_client.json betöltése…** gombbal kell kézzel
betölteni (Beállítások › Szinkron).

## Fejlesztés

```
cargo test -p vault-core          # a mag tesztjei (az URL-egyezésé is)
cd app && npm ci && npm run check # a felület típusellenőrzése
cd app && npx tauri dev           # futtatás fejlesztői módban
cd app && npx tauri build         # telepítő az adott gépre
```

A Chrome-bővítmény az `extension/` mappában van, fordítás nélkül betölthető kicsomagoltként (a rögzített
azonosítót a manifest `key` mezője adja). Fejlesztéskor az app a hidat a `npm run bridge` paranccsal
fordítja az `app/src-tauri/binaries/` mappába (a `tauri dev` és `tauri build` ezt magától megteszi).

Linuxon a Tauri-függőségek kellenek hozzá (webkit2gtk-4.1, libsoup-3, ayatana-appindicator).

## Kiadás

1. A pull requestben emeld a verziószámot a `tauri.conf.json`-ban, a `Cargo.toml`-ban, a `package.json`-ban és az
   `extension/manifest.json`-ban (és a két lock fájlban).
2. A **Build** munkafolyamat minden rendszer telepítőjét egyszerre építi meg és próbálja ki. Ha zöld, olvaszd be.
3. Told fel a `v<verzió>` címkét a `main` ágon. A **Release** munkafolyamat pontosan a kipróbált fájlokat adja ki: aláírja a
   frissítőcsomagokat, ellenőriz minden aláírást, és megnézi, hogy a telepített programok megkapják-e a frissítést. Semmi
   nem épül újra, kivéve, ha közben más is került a `main` ágra. Ha már csak a Mac hiányzik, mert sokáig vár szabad gépre,
   öt perc múlva a többi kijön, és a Mac fájljai később kerülnek ugyanabba a kiadásba; addig a Maceken nem jelenik meg a
   frissítés.

Titkos beállítások: `GOOGLE_CLIENT_JSON`, `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`,
`ANDROID_KEYSTORE`, `ANDROID_KEYSTORE_PASSWORD`. A kiadás megáll, ha az APK aláíró kulcsa nem a már kiadotté: a telefonok
nem telepítenék frissítésként.

**Melyik szám nő** (X.Y.Z): az X, ha valami megszokott dolog megszűnik, vagy a széfet az előző verzió már nem tudja
megnyitni; az Y új funkciónál; a Z javításnál és szövegváltozásnál.

**Milyen mély a próba:** az utolsó kiadás óta változott fájlok döntik el (`.github/scripts/scope.py`), mert egy Z verzió
lehet egy kijavított szó, de egy kijavított szinkron is:

- csak szöveg és fordítás: elkészülnek és ellenőrzöttek a telepítők, és a programnak minden rendszeren el kell indulnia;
- csak a felület egy része vagy a lebegő lakat: ezek próbái is;
- minden más (titkosítás, tárolás, feloldás, szinkron, bejelentkezés, frissítő), új X vagy Y, vagy ha nem dönthető el:
  minden próba.

### Építés a saját Macünkön

A GitHub ingyenes Mac gépei lassúak, és néha egy sincs szabad. A `.github/scripts/build-here.sh` a saját Macünkön, egyszerre
készíti el a Mac telepítőjét és az APK-t, lefuttatja a mag tesztjeit és emulátorokban az androidos próbákat, majd a fájlokat
átadja a Buildnek:

1. Commitolj, majd indítsd el a `.github/scripts/build-here.sh`-t. Néhány másodperc múlva kiírja, hogy „push now”.
2. Told fel az ágat, és nyisd meg a pull requestet. A Build látja, hogy a Mac dolgozik, maga csak a windowsos telepítőt
   készíti el, és vár.
3. A Build a GitHub egy tiszta Macjén kipróbálja a Mac telepítőjét, és aláírja az APK-t. A beolvasztás és a kiadás ugyanaz,
   mint fent.

Ha a gép ki van kapcsolva, nincs teendő: a Build mindent maga készít el, csak lassabban. Ha a script hibázik, a Buildnél a
*Re-run all jobs* ugyanezt teszi. Hetente kétszer a Build amúgy is mindent maga készít el.

A gépen nincs aláíró kulcs, és semmi olyan nem fut rajta, amit a GitHub indíthatna: csak az, amit ott kézzel indítanak.
**Másvalaki pull requestjén soha ne indítsd el.**

Egyszer kell hozzá, minden a `~/.perecix-build` mappában (a rendszerbe és a parancssor beállításaiba nem kerül semmi):
`rustup` és `cargo` a Mac és az Android célrendszereivel, egy JDK 17 a `jdk`-ban, az androidos eszközök az `sdk`-ban
(parancssori eszközök, platform tools, platform és build tools, NDK, emulátor, az `android-35;google_apis;arm64-v8a`
rendszerkép), és a `google_client.json`. `--no-hand` nélkül egy bejelentkezett `gh` is.

### Építés a saját PC-nken

A `.github/scripts/build-here-windows.sh` ugyanez windowsos gépre: elkészíti a windowsos telepítőt és az APK-t, emulátorokban
lefuttatja az androidos próbákat, majd átadja a fájlokat. A Build közben elkészíti a Mac telepítőjét, egy tiszta gépen
kipróbálja a windowsost, és aláírja az APK-t; a kiadás most is megjelenhet, mielőtt a Mac elkészül. Commitolj, indítsd el
PowerShellből, és ha kiírja, hogy „push now”, told fel az ágat:

```
& "$env:ProgramFiles\Git\bin\bash.exe" .github/scripts/build-here-windows.sh
```

A telepítőt a PC nem próbálja ki: ahhoz le kellene állítania az ott telepített Safe-et, és a széfje mappájába írna. Amit fent az
aláíró kulcsról, a mások pull requestjéről és a hibákról írtunk, itt is érvényes. Ugyanazon a tartalmon a két gép közül csak az
egyik dolgozzon.

Egyszer kell hozzá, minden a `~/.perecix-build` mappában (vagy a `PERECIX_BUILD`-ben megadottban): `rustup` és `cargo` az
Android célrendszereivel (`aarch64`, `armv7`), egy JDK 17 a `jdk`-ban, az androidos eszközök az `sdk`-ban, mint a
Macen, de az `android-35;google_apis;x86_64` rendszerképpel, `jq` és egy bejelentkezett `gh` a `bin`-ben, és a
`google_client.json`. Magára a gépre Git, Node 22, Python 3, a Visual Studio C++ eszközei kellenek, és a Windows szolgáltatásai
között bekapcsolt *Windows Hypervisor Platform*, mert ezen fut az emulátor.

## Ami a régi nevén maradt

A 0.7.0 előtt a program neve George Safe volt. Az alábbiakat **nem szabad átnevezni**, mert a felhasználók
meglévő széfje, bejelentkezése vagy a frissítés függ tőlük. A felületen egyik sem látszik.

| Mi | Miért |
|---|---|
| Alkalmazásazonosító (`hu.gyorgyreti.georgesafe`) | Androidon csak azonos azonosítójú és aláírású app frissíthető; az asztali gépeken ehhez tartoznak a WebView adatai |
| Adatmappa (`George Safe`) | itt van a széf, a beállítások és a párosítások |
| A Google-bejelentkezés kulcstár-bejegyzése (`George Safe`) | nélküle újra össze kellene kötni az appot a Google Drive-val |
| A széf formátumjele és a titkosításhoz használt feliratok (`george-safe…`) | nélkülük a meglévő széf vagy a helyreállító kulcs nem használható |
| Programfájlok (`george-safe.exe`, `george-safe-bridge.exe`), automatikus indítás bejegyzése | a parancsikonok, az automatikus indítás és a futó Chrome-híd ezekre mutat |
| A böngészőhíd neve és a bővítmény kulcsa | a már betöltött bővítmény ezzel éri el az appot |
| Android-aláírókulcs neve, és a kiadás `george-safe-*.apk` fájlja | a telefonon lévő 0.6.x ezen a néven tölti le a frissítést |

A 0.9.2 óta a gyors feloldás (`Perecix Safe quick unlock`) és a frissítés utáni újraindítás (`Perecix Safe update`)
bejegyzésének új neve van; az app a régit is olvassa. Macen a gyors feloldás az első használatkor áll át; Windowson a
Windows Hello-kulcs a régi nevén marad, amíg újra be nem kapcsolják a gyors feloldást, mert Hello-kulcsot nem lehet
átnevezni.

A Drive-on lévő fájl neve (`vault.gsafe`) nem tartalmazta a régi nevet. A `GOOGLE_CLIENT_JSON` klienst sem szabad
másikra cserélni: a rejtett mappa a Google-projekthez tartozik. A frissítés aláírókulcsa is változatlan.
A régi `gyorgyreti/george-safe` néven ne jöjjön létre új tároló: a 0.6.x frissítője a GitHub
átirányításán át éri el a kiadásokat.
