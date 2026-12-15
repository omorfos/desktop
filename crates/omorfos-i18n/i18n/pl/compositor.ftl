### Własne słowa kompozytora po polsku.
### Translated by a machine, and not yet read by someone who speaks Polish.

close = Zamknij
move = Przenieś
resize = Zmień rozmiar
maximize = Maksymalizuj
minimize = Minimalizuj
fullscreen = Pełny ekran
tile = Ułóż obok
left-half = Lewa połowa
right-half = Prawa połowa
top-half = Górna połowa
bottom-half = Dolna połowa
shade = Zwiń
keep-above = Zawsze na wierzchu
stick = Na wszystkich obszarach
send = Przenieś na obszar
new-workspace = Nowy obszar roboczy
beside = Obok: { $workspace }

choose-place = Wybierz, gdzie ma się znaleźć to okno
placed = { $arrangement }: to okno { $part }
two-side-by-side = Dwa obok siebie
one-above-the-other = Jedno nad drugim
one-beside-two = Jedno obok dwóch
two-beside-one = Dwa obok jednego
one-above-two = Jedno nad dwoma
two-above-one = Dwa nad jednym
four-quarters = Cztery ćwiartki
on-the-left = po lewej
on-the-right = po prawej
at-the-top = u góry
at-the-bottom = na dole
at-the-top-left = w lewym górnym rogu
at-the-top-right = w prawym górnym rogu
at-the-bottom-left = w lewym dolnym rogu
at-the-bottom-right = w prawym dolnym rogu

screens-configured = Tak, jak w config.yaml
screens-mirrored = Lustrzane: każdy ekran pokazuje to, co { $first }
screens-alone = Tylko { $alone }: pozostałe są wyłączone
keep-screens = Zachować ten układ ekranów?
screens-back-in = Wrócą do poprzedniego układu za { $left } { $left ->
    [one] sekundę
    [few] sekundy
    [many] sekund
   *[other] sekundy
}.
put-back = Przywróć
keep = Zachowaj
screens-kept = Ekrany zostają tak, jak są
screens-back = Ekrany wróciły do poprzedniego układu
only-one-screen = Jest tylko jeden ekran, więc może stać tylko w jeden sposób

not-held = nie można tu ponownie uruchomić kompozytora: nic by go nie uruchomiło, tak jak robi to omorfos-hold, gdy omorfos jest całą sesją
older = omorfos został zaktualizowany, ale nowa wersja się nie uruchamia, więc działa poprzednia: to, co aktualizacja miała naprawić, nie jest jeszcze naprawione
updated = omorfos został zaktualizowany do nowej wersji, która czekała, jak długo mogła, na chwilę, gdy sesja nie była używana
log-in-again = omorfos został zaktualizowany; nowa wersja zostanie użyta po ponownym zalogowaniu
waits-for-x11 = omorfos został zaktualizowany; nowa wersja zostanie przejęta, gdy programy przestaną korzystać z X11, albo po ponownym zalogowaniu
restart-uses-x11 = Przed ponownym uruchomieniem omorfos zamknij programy korzystające z X11. Programy działające na Waylandzie też mogą korzystać z X11.
x11-check-failed = Nie można sprawdzić, które programy korzystają z X11. Ponowne uruchomienie omorfos mogłoby je zamknąć. Zaloguj się ponownie, aby skorzystać z nowej wersji.
not-starting = nowa wersja omorfos, `{ $program }`, nie uruchamia się ({ $why }), więc działająca zostaje, dopóki nie zostanie zainstalowana inna
keeps-stopping = `{ $program }` ciągle się zatrzymuje i nie zostanie ponownie uruchomiony aż do ponownego zalogowania
locker-keeps-stopping = Program blokujący ekran ciągle się zatrzymuje przy zablokowanej sesji: z innego terminala wirtualnego `omorfosctl action lock` uruchomi go ponownie
no-locker = nic nie jest ustawione do blokowania sesji, bo `locker` w config.yaml to `null`: usuń ten wiersz, by blokować programem omorfos-lock, albo wskaż inny program blokujący ekran, na przykład `locker: [swaylock, -f]`
keyboard-layout-invalid = config.yaml: układ klawiatury `{ $layout }` (wariant `{ $variant }`, opcje `{ $options }`) jest nieprawidłowy; zostaje poprzedni układ
cannot-start = nie można uruchomić `{ $program }`: { $why }
cannot-find = nie można uruchomić `{ $program }`, bo nie jest zainstalowany: zainstaluj go albo wskaż w konfiguracji inny w jego miejsce
cannot-forget-typed = nie można zapomnieć tego, co wpisano w programie uruchamiającym, w `{ $path }`: { $why }
x11-cannot-run = nie można uruchamiać programów napisanych dla X11: { $why }
x11-sockets-read-only = nie można uruchamiać programów napisanych dla X11: do /tmp/.X11-unix, gdzie serwery X umieszczają swoje gniazda, nie można zapisywać ({ $why })
x11-sockets-read-only-wsl = nie można uruchamiać programów napisanych dla X11 wewnątrz omorfos: WSL utrzymuje /tmp/.X11-unix tylko do odczytu, dla własnego serwera X ({ $why }); nie dotyczy to programów napisanych dla Waylanda
x11-cannot-manage = nie można zarządzać programami napisanymi dla X11: { $why }
x11-restarted = serwer X zatrzymał się i został uruchomiony ponownie; działające programy napisane dla X11 zostały zamknięte
x11-keeps-stopping = serwer X ciągle się zatrzymuje; programy napisane dla X11 nie będą działać aż do ponownego zalogowania
glass-solid-unmade = Szkło jest rysowane jako pełne: nie udało się utworzyć rozmycia tej karty graficznej ({ $why })
glass-solid-untried = Szkło jest rysowane jako pełne: rozmycie tej karty graficznej nie zdołało rozmyć obrazu próbnego
glass-solid-otherwise = Szkło jest rysowane jako pełne: rozmycie tej karty graficznej rozmywa inaczej, niż powinno, nawet o { $most } na 255

a-program = Program
every-key = { $program } ma wszystkie klawisze poza Super, gdy ma klawiaturę: Super+Escape je odbiera
refused = `{ $program }` chciał { $asked ->
    [capture] robić zdjęcia ekranu
    [pointer] śledzić wskaźnik
    [panel] umieścić panel na ekranie
   *[lock] zablokować sesję
} i nie otrzymał zgody; aby mu pozwolić, niech omorfos uruchamia go z `may: [{ $role }]`, z `autostart` w config.yaml albo z klawisza w keys.yaml
screen-sharing = Udostępnianie ekranu
stop-taking = Zatrzymaj { $program }
begun-taking = { $program } zaczął robić zdjęcia twojego ekranu
taking = { $program } robi zdjęcia { $window ->
    [yes] okna na tym ekranie
   *[no] tego ekranu
}
shown-through = { $program } widzi { $window ->
    [yes] okno na tym ekranie
   *[no] ten ekran
}, przez { $through }
records-microphone = { $program } nagrywa z mikrofonu
records-sound = { $program } nagrywa odtwarzany dźwięk
uses-camera = { $program } używa kamery
taken-ago = Przed chwilą robiono zdjęcia tego ekranu
sound-ago = Przed chwilą nagrywano dźwięk
camera-ago = Przed chwilą używano kamery

problems-heading = Problemy (kliknij, aby zamknąć)
problems-more = … i jeszcze { $hidden }

this-computer = Ten komputer
thing = { $kind ->
    [Processor] Procesor
    [Memory] Pamięć
    [Graphics] Grafika
    [Storage] Dyski
    [System] System
    [Screens] Ekrany
   *[other] { $kind }
}
credits = { $heading ->
    [built-in] Wbudowane
    [used-to-make-what-is-shipped] Użyte do zbudowania tego, co dostarczane
    [recommended-by-the-packages-not-shipped] Zalecane przez pakiety, niedostarczane
    [thanks] Podziękowania
   *[other] { $original }
}
licence = Na licencji MIT
put-away = Naciśnij { $key } lub kliknij obok, aby zamknąć
copy = Kopiuj
copied = Skopiowano

## Karta najważniejszych skrótów (ADR 120).
keys-heading = Skróty klawiszowe
keys-programs = Programy i okna
keys-workspaces = Obszary robocze
keys-screen = Ekran
keys-session = Sesja
keys-terminal = Otwórz terminal
keys-launcher = Otwórz program uruchamiający
keys-menu = Otwórz menu
keys-switch-programs = Wróć do poprzedniego programu albo przytrzymaj Alt, by wybrać
keys-next-window = Przejdź do następnego okna programu
keys-quit-program = Zakończ program: zamknij wszystkie jego okna
keys-minimize = Zminimalizuj okno
keys-hide-program = Ukryj program
keys-hide-others = Ukryj wszystkie inne programy
keys-maximize = Zmaksymalizuj okno albo przywróć je
keys-left-half = Ustaw okno na lewej połowie
keys-right-half = Ustaw okno na prawej połowie
keys-fullscreen = Włącz albo wyłącz pełny ekran okna
keys-overview = Pokaż wszystkie okna obszaru
keys-program-windows = Pokaż tylko okna programu na wierzchu
keys-copy-paste = Kopiuj, wytnij, wklej i cofnij
keys-every = Zobacz wszystkie skróty
keys-first-workspace = Przejdź do pierwszego obszaru, a z 2 do 9 do pozostałych
keys-send-to-first = Przenieś okno na pierwszy obszar, a z 2 do 9 na pozostałe
keys-next-workspace = Przejdź do następnego obszaru
keys-previous-workspace = Przejdź do poprzedniego obszaru
keys-move-workspace-right = Przesuń obszar o jedno miejsce w prawo
keys-move-workspace-left = Przesuń obszar o jedno miejsce w lewo
keys-screenshot = Zrób zdjęcie wszystkich ekranów
keys-screenshot-picked = Wybierz, czego zdjęcie zrobić
keys-lock = Zablokuj ekran
keys-log-out = Wyloguj, pytając najpierw

terminal = Terminal
run = Uruchom…
browser = Przeglądarka
files = Pliki
editor = Edytor
settings = Ustawienia
stay-awake = Nie usypiaj
about-omorfos = O omorfos
lock-screen = Zablokuj ekran
sleep = Uśpij
log-out-session = Wyloguj…
restart-machine = Uruchom ponownie…
shut-down-machine = Wyłącz…

restart-ask = Uruchomić ponownie teraz?
shut-down-ask = Wyłączyć teraz?
log-out-ask = Wylogować teraz?
restart-in = Ponowne uruchomienie za { $left } { $left ->
    [one] sekundę
    [few] sekundy
    [many] sekund
   *[other] sekundy
}
shut-down-in = Wyłączenie za { $left } { $left ->
    [one] sekundę
    [few] sekundy
    [many] sekund
   *[other] sekundy
}
log-out-in = Wylogowanie za { $left } { $left ->
    [one] sekundę
    [few] sekundy
    [many] sekund
   *[other] sekundy
}
leave-unsaved = To, co nie jest zapisane w otwartych programach, przepadnie.
cancel = Anuluj
restart = Uruchom ponownie
shut-down = Wyłącz
log-out = Wyloguj

nothing-opens = { $application ->
    [browser] Nie ustawiono przeglądarki: wybierz ją w ustawieniach systemu albo ustaw x-scheme-handler/https w mimeapps.list
    [files] Nie ustawiono menedżera plików: ustaw inode/directory w mimeapps.list
    [editor] Nie ustawiono edytora tekstu: ustaw text/plain w mimeapps.list
   *[settings] omorfos nie ma jeszcze własnych ustawień
}
moving-window = Przenoszenie okna { $program }
resizing-window = Zmiana rozmiaru okna { $program }
moving-at = { $x } px, { $y } px
resizing-to = { $width } × { $height } px
keyed-move = przenieś o 10 px
keyed-resize = zmień rozmiar o 10 px
keyed-larger = o 50 px naraz
keyed-finer = o 1 px naraz
keyed-keep = zostaw
keyed-cancel = przywróć
key-space = Spacja
key-up = Góra
key-down = Dół
key-left = Lewo
key-right = Prawo

welcome-title = Witaj w omorfos
welcome-greeting = Kilka kroków, by urządzić go po swojemu. Każdy można później zmienić, a zamknięcie karty zostawia wszystko tak, jak jest.
welcome-keys = Najważniejsze klawisze
welcome-scheme = Jasny czy ciemny
welcome-wallpaper = Tapeta
welcome-applications = Co czym się otwiera
welcome-dark = Ciemny
welcome-light = Jasny
welcome-auto = Wraz z porą dnia
welcome-prism = Pryzmat
welcome-spill = Rozlew
welcome-horizon = Horyzont
welcome-facets = Fasety
welcome-ground = Grunt
welcome-web = Internet
welcome-files = Pliki
welcome-mail = Poczta
welcome-pictures = Obrazy
welcome-music = Muzyka
welcome-video = Wideo
welcome-none-set = Nie ustawiono
welcome-chosen-elsewhere = Na razie wybiera je system; Ustawienia pozwolą je zmienić.
welcome-back = Wstecz
welcome-next = Dalej
welcome-finish = Gotowe
welcome-refused = config.yaml pozostał bez zmian: { $why }
refused-unread = nie da się odczytać pliku: { $why }
refused-too-large = plik jest większy niż { $most } KiB, które da się odczytać
refused-mistaken = ma błąd, który trzeba najpierw poprawić: { $why }
refused-unreadable = po tej zmianie nie dałoby się go odczytać: { $why }
refused-unsafe = nie dało się bezpiecznie wprowadzić zmiany
refused-unparsed = nie da się go odczytać: { $why }
refused-documents = ma więcej niż jeden dokument
refused-no-room = nie można dodać klucza tam, gdzie miałby się znaleźć
refused-no-key = nie podano żadnego klucza
refused-twice = `{ $key }` jest zapisany więcej niż raz
refused-written = `{ $key }` jest zapisany w sposób, którego nie da się tu zmienić
welcome-unmarked = Nie udało się zapamiętać, że karta powitalna została zamknięta, więc pojawi się przy następnym logowaniu: { $why }
