# Hibalista és kérések

A felhasználói tesztelés során gyűjtött hibák és módosítási kérések. Egyszerre javítjuk őket.

## Nyitott

1. **„A fülön látszik” alapból bekapcsolva:** új bejegyzésnél legyen alapértelmezetten bepipálva.
2. **Kattintás a fülre:** sima nyit/zár váltás legyen – ha a panel nyitva van, záródjon be, ha zárva, nyíljon ki. Ne rögzítse (ne „lockolja”) a panelt.
3. **A fül húzása:** húzás közben a fül folyamatosan oda tapadjon (a legközelebbi szélre), ahová elengedéskor kerülne, és húzás közben legyen jól látható kiemelés.
4. **Jelszóerősség a meglévő jelszavaknál:** a már elmentett bejegyzések részleteinél ne látszódjon a jelszó erőssége.
5. **Gyorsbillentyű a panel megnyitásához:** nem kell (most Win+Shift+P).

## Kész

- **Telepítő:** a befejező oldalon volt egy felirat nélküli jelölőnégyzet (az asztali parancsikon), mert a Tauri-sablonban nincs magyar fordítás. Saját magyar fordításfájl került be (`app/src-tauri/nsis/Hungarian.nsh`).
