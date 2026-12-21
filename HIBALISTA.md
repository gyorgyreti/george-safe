# Hibalista és kérések

A felhasználói tesztelés során gyűjtött hibák és módosítási kérések. Egyszerre javítjuk őket.

## Nyitott

1. **„A fülön látszik” alapból bekapcsolva:** új bejegyzésnél legyen alapértelmezetten bepipálva.
2. **Kattintás a fülre:** sima nyit/zár váltás legyen – ha a panel nyitva van, záródjon be, ha zárva, nyíljon ki. Ne rögzítse (ne „lockolja”) a panelt.
3. **A fül húzása:** húzás közben a fül folyamatosan oda tapadjon (a legközelebbi szélre), ahová elengedéskor kerülne, és húzás közben legyen jól látható kiemelés.
4. **Jelszóerősség csak új jelszónál:** a már elmentett jelszavaknál (részletek és szerkesztés) ne látszódjon; csak akkor, ha új jelszót írnak be vagy generálnak.
5. **Gyorsbillentyű a panel megnyitásához:** teljesen kivenni a programból és a beállításokból is (most Win+Shift+P).
6. **Késleltetés:** nyitás alapból 0 ms; zárás alapból a legkisebb engedett érték, 100 ms marad (most 150 és 400 ms). A fül és a panel közötti résen átmozdulva most sem záródik be, ez maradjon így.
7. **Új bejegyzés a kukában:** a Kuka nézetben a jobb oldali üres részen megjelenik az „Új bejegyzés” gomb – ott ne legyen (helyette pl. „A kukából 30 napig visszaállíthatók a törölt bejegyzések.”).

## Kész

- **Telepítő:** a befejező oldalon volt egy felirat nélküli jelölőnégyzet (az asztali parancsikon), mert a Tauri-sablonban nincs magyar fordítás. Saját magyar fordításfájl került be (`app/src-tauri/nsis/Hungarian.nsh`).
