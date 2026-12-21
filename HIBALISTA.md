# Hibalista és kérések

A felhasználói tesztelés során gyűjtött hibák és módosítási kérések. Egyszerre javítjuk őket.

## Nyitott

(nincs)

## Kész (0.6.5)

- **Beállítások:** mentéskor nem ugrik le a tartalom, a „Mentve” üzenet a sarokban lebeg.
- **Chrome-bővítmény:** a George Safe ablaka a mező fölött nyílik, hogy a Chrome jelszólistája ne takarja el.

## Kész (0.6.4)

- **Frissítés futó Chrome mellett:** a telepítő a futó böngészőhidat átnevezi, az app indításkor törli a régit; a frissítés nem akad el.
- **Fiókválasztó a bővítményben:** ha több fiók illik az oldalra, választhatsz; 10 mp után az elsővel megy tovább.
- **Frissítéskor nem villan fel a Windows Hello PIN-kérés:** telepítés közben nincs gyors feloldás.

## Kész (0.6.3)

- **Chrome-bővítmény, Google-belépés:** a jelszó lépésénél is kitölt és továbblép (a kétlépéses belépést nem veszi egy oldalnak, és megvárja a Tovább gombot).

## Kész (0.6.2)

- **Elakadt frissítés:** a telepítő nem tudta felülírni a Chrome által futtatott böngészőhidat; most telepítés és eltávolítás előtt leállítja.

## Kész (0.6.1)

- **Chrome-párosítás Windowson:** a böngészőhíd az első válasz után elakadt; most aszinkron csővel megy, a párosítás működik.
- **Párosítási kérdés:** a szerkesztőablakhoz kötve, előtérben jön fel (nem a Chrome mögött).
- **Böngésző beállítás:** a chrome://extensions szöveg is kijelölhető.

## Kész (0.6.0)

- **Android-alkalmazás:** telefonra igazított felület, Google-szinkron, import és export, ujjlenyomatos gyors feloldás, érzékenynek jelölt vágólap.
- **Lebegő buborék Androidon:** húzható lakat más alkalmazások fölött; koppintásra a fülre tett bejegyzések, jelszómásolás után vissza az előző alkalmazásba.
- **Böngésző beállítás:** a bővítmény mappájának útvonala kijelölhető és másolható.

## Kész (0.4.3)

- **Frissítés után nem kell újra mesterjelszó:** telepítés előtt a széfkulcs legfeljebb 5 percre a rendszer kulcstárába kerül, az új verzió indításkor ezzel old fel, és azonnal törli.

## Kész (0.4.2)

- **Képernyőmegosztás:** az ablakok rejtése alapból ki van kapcsolva (TeamViewerrel sem látszottak); a Beállítások › Biztonság alatt bekapcsolható.

## Kész (0.4.1)

- **Hol a fül?** gomb a szerkesztő oldalsávjában, a Beállítások › Fül és panel oldalon és a tálcaikon menüjében: a fület láthatóvá teszi, felvillantja, a szélén megjelenik a jelzősáv, és kiírja, hol van.

## Kész (0.4.0)

- **Import** más jelszókezelőkből (KeePass KDBX/CSV, Bitwarden JSON/CSV, 1Password, Chrome, Edge, Firefox, LastPass), előnézettel és az ismétlődők kihagyásával.
- **Gyors feloldás** Windows Hellóval és Touch ID-val; a mesterjelszót a beállított időnként (alapból 14 naponta) így is kéri.

## Kész (0.2.1)

8. **Eltávolító: üres feliratok.** Az eltávolító első oldalán egy felirat nélküli jelölőnégyzet (az „Alkalmazásadatok törlése”), eltávolítás közben pedig egy üres szövegű OK/Mégse ablak (a „George Safe fut, az OK-val leállítható” üzenet). Valószínűleg a 0.1-es telepítés eltávolítója volt, amelyben még nem volt magyar fordítás; ellenőrizni kell, hogy a 0.2.0-s eltávolítóban rendben van-e.
9. **Vágólap törlése alapból „soha”.** A beállítás mellé megjegyzés: bizonyos eszközökön eltérhet (pl. vágólapkezelő programok, Windows vágólap-előzmények). A meglévő 15 mp-es alapértéket is át kell állítani.

## Kész (0.2.0)

1. **„A fülön látszik” alapból bekapcsolva:** új bejegyzésnél legyen alapértelmezetten bepipálva.
2. **Kattintás a fülre:** sima nyit/zár váltás legyen – ha a panel nyitva van, záródjon be, ha zárva, nyíljon ki. Ne rögzítse (ne „lockolja”) a panelt.
3. **A fül húzása:** húzás közben a fül folyamatosan oda tapadjon (a legközelebbi szélre), ahová elengedéskor kerülne, és húzás közben legyen jól látható kiemelés.
4. **Jelszóerősség csak új jelszónál:** a már elmentett jelszavaknál (részletek és szerkesztés) ne látszódjon; csak akkor, ha új jelszót írnak be vagy generálnak.
5. **Gyorsbillentyű a panel megnyitásához:** teljesen kivenni a programból és a beállításokból is (most Win+Shift+P).
6. **Késleltetés:** nyitás alapból 0 ms; zárás alapból a legkisebb engedett érték, 100 ms marad (most 150 és 400 ms). A fül és a panel közötti résen átmozdulva most sem záródik be, ez maradjon így.
7. **A kuka kikerül:** a Kuka nézet és funkció megszűnik (ezzel az „Új bejegyzés a kukában” hiba is). Törléskor megerősítő kérdés jelenjen meg figyelmeztetéssel: a törlés végleges, nem vonható vissza, és minden szinkronizált gépről eltűnik.

## Kész (0.1.x)


- **Telepítő:** a befejező oldalon volt egy felirat nélküli jelölőnégyzet (az asztali parancsikon), mert a Tauri-sablonban nincs magyar fordítás. Saját magyar fordításfájl került be (`app/src-tauri/nsis/Hungarian.nsh`).
