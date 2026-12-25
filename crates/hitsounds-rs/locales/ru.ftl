# Текст интерфейса hitsounds-rs: русский (D-150, D-151).
#
# Глоссарий терминов osu! hitsounding:
# - Base layer = Базовый слой
# - Difficulty layer = Слой сложности
# - Difficulty = Сложность
# - Mapset = Мапсет
# - Channel = Канал
# - Channel rack = Стойка каналов
# - Step pad / Step = Шаг
# - Hit = Удар
# - Moment = Момент
# - Sample = Сэмпл
# - Sample set = Набор сэмплов (Normal / Soft / Drum)
# - Hitsound = Хитсаунд
# - Hit volume = Громкость ударов
# - Drum stem = Дорожка ударных
# - Keysounds = Кисаунды
# - Keysound kit = Набор кисаундов
# - Piano roll = Пиано-ролл
# - Bookmark = Закладка
# - Kiai = Kiai
# - Greenline = Зелёная линия
# - Redline = Красная линия
# - Fallback = Замена (Запасной канал)
# - Orphaned = Без объекта
# - Matched = Совпало
# - Override = Переопределение
# - Канонические термины osu! (hitnormal, hitwhistle, hitfinish, hitclap,
#   sliderslide, slidertick, sliderwhistle, .osu, Normal/Soft/Drum и т. д.)
#   сохраняются без перевода (D-153).

## Выбор языка, закреплён над вкладками настроек приложения (D-150)

language-label = Язык
language-hint = Язык интерфейса. Каждый язык указан под своим собственным названием, чтобы вы всегда могли найти свой.
language-system-default = Как в системе ({ $language })

## Заголовок окна: кнопки окна и меню «Файл», «Правка», «Вид», «Инструменты», «Справка» (D-61)

menu-close = Закрыть
menu-restore = Восстановить
menu-maximize = Развернуть
menu-minimize = Свернуть
menu-file = Файл
menu-new-project-from-mapset = Новый проект из мапсета…
menu-new-project-from-a-hitsounded = Новый проект из сложности с хитсаундами…
menu-new-pattern = Новый паттерн…
menu-open-project = Открыть проект…
menu-open-recent = Недавние проекты
menu-the-project-file-could-not = Файл проекта не найден
menu-save-project = Сохранить проект
menu-close-project = Закрыть проект
menu-back-to-the-editor = Вернуться в редактор
menu-export = Экспорт…
menu-import-midi = Импорт MIDI…
menu-import-hitsounds-from-a-difficulty = Импорт хитсаундов из сложности…
menu-reload-midi = Перезагрузить MIDI
menu-linked-midi = Связанный MIDI
menu-reload = Перезагрузить
menu-edit-link-settings = Настройки связи…
menu-edit-volume-curve = Изменить кривую громкости выбранного канала
menu-unlink = Отвязать
menu-project-settings = Настройки проекта…
menu-change-mapset = Сменить мапсет…
menu-app-settings = Настройки…
menu-exit = Выход
menu-edit = Правка
menu-undo = Отменить
menu-redo = Повторить
menu-select-all-hits = Выделить все удары
menu-deselect = Снять выделение
menu-delete-selected-hits = Удалить выделенные удары
menu-cut-selected-hits = Вырезать выделенные удары
menu-copy-selected-hits = Копировать выделенные удары
menu-paste-at-the-playhead = Вставить в позицию курсора
menu-place-hit-at-the-playhead = Поставить удар в позицию курсора
menu-group-selected-notes-into-moments = Сгруппировать ноты в моменты
menu-add-channel = Добавить канал
menu-rename-selected-channel = Переименовать канал
menu-view = Вид
menu-zoom-in = Приблизить
menu-zoom-out = Отдалить
menu-zoom-in-gesture = { $alt }+Колесо вверх
menu-zoom-out-gesture = { $alt }+Колесо вниз
menu-fit-the-whole-song = Показать всю песню
menu-follow-the-playhead = Следовать за курсором
menu-keep-the-playhead-in-place = Держать курсор на месте
menu-show-the-waveform = Показать волновую форму
menu-show-clips-strip = Показывать полосу клипов
menu-layer = Слой
menu-base-all-difficulties = Базовый (все сложности)
menu-interface-scale = Масштаб интерфейса
menu-larger = Крупнее
menu-smaller = Мельче
menu-command-palette = Палитра команд…
menu-tools = Инструменты
menu-snap = Привязка
menu-listen-to = Прослушивать
menu-song = Песня
menu-drum-stem = Дорожка ударных
menu-no-stem-yet-separate-or = Дорожки ещё нет: отделите или импортируйте её в меню «Инструменты»
menu-mute-music = Выключить музыку
menu-mute-all-channels = Заглушить все каналы
menu-next-issue = Следующая проблема
menu-previous-issue = Предыдущая проблема
menu-previous-bookmark = Предыдущая закладка
menu-next-bookmark = Следующая закладка
menu-go-to-the-start = В начало
menu-refresh-from-the-mapset = Обновить из мапсета
menu-cancel-drum-separation = Отменить отделение ударных
menu-separate-drum-stem-from-the = Отделить дорожку ударных от песни
menu-import-drum-stem = Импортировать дорожку ударных…
menu-help = Справка
menu-gestures-and-shortcuts = Жесты и горячие клавиши
menu-about-hitsounds-rs = О hitsounds-rs
menu-warnings = Предупреждения  { $count }
menu-make-pattern = Сделать паттерн из выделения
menu-collapse-all-groups = Свернуть все группы
menu-expand-all-groups = Развернуть все группы
menu-reset-all-row-heights = Сбросить высоту всех строк

## Строка состояния (D-57)

status-unsaved-changes = Есть несохранённые изменения
status-saved = Сохранено
status-no-project-open = Проект не открыт
status-show-the-warnings = Показать предупреждения
status-warnings =
    { $count ->
        [one] { $count } предупреждение
        [few] { $count } предупреждения
       *[many] { $count } предупреждений
    }
status-snap = Привязка 1/{ $divisor }
status-selected = Выделено: { $count }

## Главная страница: заголовок, первичная настройка (D-161) и недавние проекты

home-a-hitsound-workspace-for-osu = Рабочее пространство для хитсаундинга в osu!stable
home-new-project-from-mapset = Новый проект из мапсета
home-set-skin-folder = Указать папку скина
home-open-project = Открыть проект…
home-open-project-json = Открыть project.json
home-start-from-hitsounds = Начать с хитсаундов…
home-start-a-project-from-a = Создать проект из сложности с хитсаундами (osu!standard, osu!catch или слой osu!mania): смешанные сэмплы разделяются на отдельные каналы по звукам
home-base-layer = Базовый слой
home-difficulty-layer = Слой сложности
home-ready = Готово
home-setup-ready = Настройка · Готово
home-collapse = Свернуть
home-configure = Настроить
home-get-set-up = Первичная настройка
home-choose-your-samples-then-open = Выберите сэмплы, затем откройте или создайте проект
home-required = Обязательно
home-skin-samples = Сэмплы скина
home-default-samples-configured = Стандартные сэмплы настроены
home-for-default-hitsounds-in-preview = Для стандартных хитсаундов в предпрослушивании и экспорте
home-choose-folder = Выбрать папку…
home-osu-songs-folder = Папка Songs из osu!
home-mapsets-can-be-picked-by = Мапсеты можно выбирать по названию
home-pick-mapsets-by-name-instead = Выбирать мапсеты по названию вместо обзора папок
home-optional-extras = Дополнительно
home-sample-library = Библиотека сэмплов
home-library-folders-configured = Папки библиотеки настроены
home-optional-folders-for-your-own = Дополнительные папки с вашими сэмплами
home-add-folder = Добавить папку…
home-drum-separation = Отделение ударных
home-drums-model-configured = Модель ударных настроена
home-the-model-script-made-a = Скрипт создал модель
home-separate-drum-stems-in-the = Отделять дорожки ударных прямо в приложении
home-use-model = Использовать
home-make-model = Создать модель…
home-keysounds = Кисаунды
home-kits-in-your-library-and = Найдены наборы в библиотеке и добавлены SoundFont
home-keysound-kits-found-in-your = В библиотеке найдены наборы кисаундов
home-soundfonts-added-for-instrument-channels = Добавлены SoundFont для инструментальных каналов
home-kits-or-a-soundfont-for = Наборы или SoundFont для инструментов и MIDI
home-add-soundfont = Добавить SoundFont…
home-recent-projects = Недавние проекты
home-projects-you-open-will-appear = Открытые вами проекты появятся здесь.
home-pick-up-where-you-left = Продолжите с места, где остановились
home-open-a-project-json-to = Откройте файл project.json, чтобы начать.
home-open-a-saved-session = Открыть сохранённую сессию
home-project-file-is-missing = Файл проекта отсутствует
home-remove-from-recent-projects = Убрать из недавних
home-project-file-missing = Файл проекта отсутствует
home-extras-set-up = Настроено { $done } из { $total } доп. функций

## Диалоги: общие заголовки и кнопки, «Предупреждения» и «Сохранить изменения?»

dialog-app-settings = Настройки приложения
dialog-project-settings = Настройки проекта
dialog-gestures-and-shortcuts = Жесты и горячие клавиши
dialog-about-hitsounds-rs = О hitsounds-rs
dialog-warnings = Предупреждения
dialog-save-your-changes = Сохранить изменения?
dialog-command-palette = Палитра команд
dialog-choose-a-mapset = Выбор мапсета
dialog-close-dialog-esc = Закрыть окно (Esc)
dialog-settings-are-loading = Настройки загружаются.
dialog-open-a-project-to-change = Откройте проект, чтобы изменить его настройки.
dialog-this-project = этот проект
dialog-save-and-continue = Сохранить и продолжить
dialog-discard-changes = Не сохранять
dialog-cancel = Отмена
dialog-add-whole-drive = Добавить весь диск?
dialog-add-home-folder = Добавить всю домашнюю папку?
dialog-whole-drive-scan = При сканировании в список попадут все аудиофайлы на диске, включая системные звуки, и это может занять несколько минут. Сканирование можно остановить в его строке в Браузере.
dialog-home-folder-scan = При сканировании в список попадут все аудиофайлы в домашней папке, и это может занять несколько минут. Сканирование можно остановить в его строке в Браузере.
dialog-add-anyway = Всё равно добавить
dialog-save-before-leaving = Сохранить изменения в «{ $project }» перед выходом?
dialog-close-esc = Закрыть (Esc)

## Настройки проекта: мапсет, дорожка ударных (D-70), замена, одиночные добавки, звуки слайдеров

project-these-settings-are-saved-in = Эти настройки сохраняются только в данном проекте.
project-project-file = Файл проекта
project-mapset = Мапсет
project-the-osu-beatmap-folder-hitsounds = Папка мапсета osu!. hitsounds-rs перезагружает её при изменении сложностей на диске.
project-change-mapset = Сменить мапсет…
project-point-this-project-at-another = Указать другую папку для этого проекта, например настоящий мапсет после работы с копией. Каналы и удары сохранятся; отмена вернёт прежнюю папку.
project-refresh-now = Обновить
project-drum-stem = Дорожка ударных
project-none = Нет
project-plays-on-every-object-that = Звучит на каждом объекте без назначенного удара. Для каждой сложности можно выбрать свой на панели «Сложность».
project-slider-sounds = Звуки слайдеров
project-applies-wherever-a-slider-plays = Применяется везде, где слайдер использует пользовательский индекс (на индексе 0 сохраняется звук скина). Свои тики из раздела «Обзор сложности» имеют приоритет.
project-slider-slide = sliderslide
project-slider-whistle = sliderwhistle
project-slider-tick = slidertick
project-per-sample-set-normal-soft = По наборам сэмплов (Normal / Soft / Drum)
project-normal = Normal
project-soft = Soft
project-drum = Drum
project-same-as-all = Как для всех
project-skin-default = Из скина
project-silent-blank = Тишина (пустой)
project-custom-file = Свой файл
project-play-sample = Прослушать сэмпл
project-choose = Выбрать…
project-reset-to-same-as-all = Сбросить на «Как для всех»
project-clear-to-skin-default = Сбросить на звук скина
project-separated-in-hitsounds-rs = Отделено в hitsounds-rs
project-imported-file = Импортированный файл
project-this-stem-no-longer-matches = Эта дорожка больше не соответствует песне. Отделите её заново.
project-this-stem-could-not-be = Не удалось прочитать эту дорожку
project-no-drum-stem-yet = Дорожки ударных ещё нет
project-a-drum-only-track-with = Дорожка только с ударными той же длины и смещения, что и песня. Нажмите T в редакторе, чтобы слушать её вместо песни. Отделение запускает модель HT-Demucs на этом компьютере и занимает примерно половину длины песни; редактирование можно продолжать. Импорт позволяет загрузить готовую дорожку, например с сайта.
project-separating = Отделение…
project-separate-again = Отделить заново
project-separate-from-song = Отделить от песни
project-onnx-runtime-onnxruntime-dll-is = { $os ->
    [windows] Рядом с hitsounds-rs отсутствует ONNX Runtime (onnxruntime.dll). Переустановите его для отделения ударных.
    [macos] В hitsounds-rs отсутствует ONNX Runtime (libonnxruntime.dylib). Переустановите его для отделения ударных.
   *[other] Рядом с hitsounds-rs отсутствует ONNX Runtime (libonnxruntime.so). Переустановите его для отделения ударных.
}
project-choose-the-drums-model-in = Сначала выберите модель ударных в настройках приложения
project-replace-with-file = Заменить файлом…
project-import-file = Импортировать файл…
project-remove = Удалить
project-separation-needs-the-drums-model = Для отделения нужна модель ударных.
project-set-it-up-in-app = Настроить в приложении
project-per-sample-set-overridden = По наборам сэмплов (изменено: { $count })

## Настройки приложения (D-161): Настройка, Редактор, Клавиши, Обновления

settings-these-settings-apply-to-every = Эти настройки действуют для всех проектов на этом компьютере.
settings-setup-libraries = Настройка
settings-skin-songs-and-projects-folders = Папки скина, Songs и проектов, библиотеки сэмплов, SoundFont и модель ударных
settings-editor-audio = Редактор
settings-playback-hit-volume-lane-interface = Воспроизведение, дорожка громкости ударов, масштаб и анимации
settings-shortcuts = Клавиши
settings-search-and-change-every-keyboard = Поиск и изменение любых горячих клавиш
settings-updates = Обновления
settings-check-for-and-install-updates = Проверка и установка обновлений
settings-skin-sample-folder = Папка сэмплов скина
settings-the-folder-with-osu-s = Папка со стандартными хитсаундами osu! (normal-hitnormal.wav и т. д.). Каналы без собственного сэмпла берут звуки отсюда в редакторе и при экспорте.
settings-this-folder-is-not-available = Эта папка недоступна
settings-change-folder = Изменить…
settings-choose-folder = Выбрать папку…
settings-clear = Очистить
settings-osu-songs-folder = Папка Songs из osu!
settings-new-project-and-change-mapset = «Новый проект» и «Сменить мапсет» показывают мапсеты из этой папки по названию, как в выборе песен osu!. Список сохраняется между запусками и проверяется при каждом открытии.
settings-found-in-your-osu-install = Найдена в установке osu!
settings-no-osu-install-was-found = { $os ->
    [macos] Приложение osu! в папке «Программы» не найдено
    [linux] osu! под Wine не находится автоматически: укажите папку Songs в его префиксе Wine
   *[other] Установка osu! в обычном месте не найдена
}
settings-use-the-osu-install = { $os ->
    [linux] Очистить
   *[other] Взять из osu!
}
settings-forget-this-folder-and-use = { $os ->
    [linux] Забыть эту папку
   *[other] Забыть эту папку и использовать папку Songs из установки osu!, если она есть
}
settings-projects-folder = Папка проектов
settings-new-projects-are-created-here = Новые проекты создаются здесь с именем мапсета без запроса. Если папка не задана, hitsounds-rs спрашивает место каждый раз. Проекты хранятся вне мапсета, так как лишние файлы нужно удалять перед рангом.
settings-this-folder-is-not-available-2 = Эта папка недоступна, поэтому для новых проектов будет запрашиваться путь
settings-ask-each-time = Спрашивать каждый раз
settings-sample-folders = Папки сэмплов
settings-folders-with-your-own-hitsound = Папки с вашими сэмплами хитсаундов. Они отображаются в Браузере.
settings-remove-this-folder-from-the = Убрать эту папку из Браузера
settings-add-folder = Добавить папку…
settings-soundfonts = SoundFont
settings-soundfont-sf2-files-whose-presets = Файлы SoundFont (.sf2), пресеты которых могут играть инструментальные каналы. Ноты рендерятся в проект один раз для каждой клавиши и длительности.
settings-remove-this-soundfont-from-the = Удалить этот SoundFont из списка
settings-add-soundfont = Добавить SoundFont…
settings-drum-separation-model = Модель отделения ударных
settings-the-ht-demucs-ft-drums = Модель ударных HT-Demucs FT в формате ONNX для функции «Отделить от песни» в настройках проекта. hitsounds-rs не может включать её из-за неясной лицензии весов Demucs, поэтому вы создаёте её один раз на своём компьютере.
settings-this-file-is-not-available = Этот файл недоступен
settings-onnx-runtime-onnxruntime-dll-is = { $os ->
    [windows] Рядом с hitsounds-rs отсутствует ONNX Runtime (onnxruntime.dll), поэтому отделение недоступно.
    [macos] В hitsounds-rs отсутствует ONNX Runtime (libonnxruntime.dylib), поэтому отделение недоступно.
   *[other] Рядом с hitsounds-rs отсутствует ONNX Runtime (libonnxruntime.so), поэтому отделение недоступно.
}
settings-make-drums-model-ps1-made = { $os ->
    [windows] make-drums-model.ps1 создал модель:
   *[other] make-drums-model.sh создал модель:
}
settings-use-this-model = Использовать модель
settings-hitsounds-rs-loads-the-file = hitsounds-rs загрузит файл один раз, чтобы убедиться, что это модель ударных
settings-1-write-the-script-explorer = { $os ->
    [windows] 1. Создайте скрипт — Проводник откроется на нём.
    [macos] 1. Создайте скрипт — Finder откроется на нём.
   *[other] 1. Создайте скрипт — файловый менеджер откроется на нём.
}
settings-make-the-model-script = Создать скрипт модели…
settings-2-right-click-make-drums = { $os ->
    [windows] 2. Нажмите правой кнопкой на make-drums-model.ps1 и выберите «Выполнить с помощью PowerShell».
   *[other] 2. Откройте там Терминал и запустите ./make-drums-model.sh.
}
settings-it-downloads-the-official-weights = Скрипт скачает официальные веса (80 МБ) и инструменты Python для конвертации (около 1 ГБ), а затем удалит инструменты. Это займёт несколько минут.
settings-3-when-it-says-done = 3. Когда появится надпись Done, здесь станет доступна кнопка «Использовать модель».
settings-already-have-the-onnx-file = Уже есть файл .onnx? Просто выберите его.
settings-change-model = Изменить модель…
settings-choose-model = Выбрать модель…
settings-slowed-playback = Замедленное воспроизведение
settings-below-1-00-the-song = Ниже 1.00× песня замедляется с сохранением высоты тона, чтобы тихие и низкие звуки оставались слышны. Отключите, чтобы замедлять как ленту: тон станет ниже, но каждая атака останется такой же чёткой, как на полной скорости — так иногда проще оценивать тайминг.
settings-keep-the-songs-pitch-when = Сохранять высоту тона песни при замедлении
settings-sample-set-merges = Слияние наборов сэмплов
settings-when-channels-of-different-sample = Когда каналы из разных наборов сэмплов играют один тип звука одновременно, побеждает набор верхнего канала, а остальные смешиваются в него, как в Mapping Tools. Карта звучит так, как вы задумали, но игрок с отключёнными хитсаундами карты услышит только звук скина победившего набора. Включите эту опцию, чтобы видеть такие места в сложности: янтарную метку на строке канала и под ударом, а также проблему «Наборы слиты» в «Обзоре сложности».
settings-show-where-sample-sets-merge = Показывать слияние наборов сэмплов
settings-hit-volume-lane = Дорожка громкости ударов
settings-adding-a-volume-point-takes = Добавление точки громкости требует { $ctrl }+клик, чтобы случайный клик не сбил кривую. Включите эту опцию, чтобы добавлять точки обычным кликом; { $undo } отменит случайную точку.
settings-add-volume-points-with-a = Добавлять точки громкости обычным кликом
settings-overview-lock-help = Клик или перетаскивание по полосе под дорожками переносит туда курсор воспроизведения. Закрепите курсор, чтобы просматривать песню с помощью полосы: двигается только вид, а курсор остаётся на месте.
settings-overview-lock-playhead = Закрепить курсор воспроизведения в обзоре песни
settings-interface-scale = Масштаб интерфейса
settings-makes-text-and-controls-larger = Увеличивает или уменьшает текст и элементы поверх системного масштаба экрана. Клавиши масштаба ({ $larger } и { $smaller }, если вы их не меняли) переключают размеры пошагово.
settings-the-window-would-not-fit = Окно не поместится на этом экране при таком масштабе
settings-motion = Анимация
settings-reduce-motion = Уменьшить анимацию
settings-follow-the-windows-setting = Как в настройках системы
settings-following-the-windows-animation-setting = Используется системная настройка анимаций.
settings-keyboard-shortcuts = Горячие клавиши
settings-search-shortcuts = Поиск клавиш
settings-clear-the-search = Очистить поиск
settings-click-change-and-press-the = Нажмите «Изменить» и нажмите новую клавишу (можно с { $ctrl }, { $shift } или { $alt }). Если клавиша занята другим действием, она перейдёт сюда. Esc, { $copy }, { $cut } и { $paste } изменить нельзя.
settings-no-shortcut-matches-that-search = Ни одна горячая клавиша не подходит под поиск.
settings-reset-every-shortcut = Сбросить все клавиши
settings-press-a-key-esc-cancels = Нажмите клавишу (Esc — отмена)
settings-no-key = Не задано
settings-or = или
settings-change = Изменить
settings-remove-the-key = Убрать клавишу
settings-back-to-no-key-as = Вернуть «Не задано», как по умолчанию
settings-hitsounds-rs-asks-github-releases = При запуске hitsounds-rs проверяет новую версию на GitHub Releases, скачивает её в фоне и устанавливает при закрытии. Никакие другие данные не отправляются.
settings-check-for-updates-when-hitsounds = Проверять обновления при запуске hitsounds-rs
settings-restart-to-update = Перезапустить и обновить
settings-whats-new = Что нового
settings-check-now = Проверить сейчас
settings-close-hitsounds-rs-asking-to = Закрыть hitsounds-rs (предварительно предложив сохранить), установить обновление и открыть снова
settings-presets =
    { $count ->
        [one] { $count } пресет
        [few] { $count } пресета
       *[many] { $count } пресетов
    }
settings-key-reserved = { $key } использовать нельзя. { $reason }
settings-key-moved = { $key } перенесено сюда с «{ $action }», у которого теперь нет клавиши.
settings-back-to-default = Вернуть по умолчанию: { $keys }
settings-version = Версия { $version }

## Справка (F1): Как это работает (D-161)

help-shortcuts-gestures = Клавиши и жесты
help-every-key-and-mouse-gesture = Все клавиши и жесты мыши с учётом ваших настроек
help-how-it-works = Как это работает
help-the-four-ideas-behind-a = Четыре главные идеи проекта хитсаундов
help-base-vs-difficulty-layers = Базовый слой и слои сложностей
help-3-4-osu-slots-priority = Сетка 3×4 слотов osu! и приоритет
help-osu-has-twelve-sounds-three = В osu! двенадцать звуков: три набора сэмплов по строкам (Normal, Soft, Drum) и четыре звука по столбцам (Normal, Whistle, Finish, Clap). Назначайте одновременно звучащим каналам разные столбцы. Если каналы делят слот, побеждает тот, что выше в стойке — перетаскивайте строки, чтобы менять приоритет.
help-three-volume-controls = Три регулятора громкости
help-channel-volume-sets-the-balance = Громкость канала задаёт баланс между каналами и экспортируется. Дорожка громкости ударов меняет громкость во времени и экспортируется в зелёные линии. Уровни прослушивания в Микшере влияют только на то, что слышите вы при редактировании, и никогда не экспортируются.
help-safe-export-backups = Безопасный экспорт и резервные копии
help-direct-export-backs-up-every = Прямой экспорт сначала создаёт резервные копии всех затрагиваемых .osu и сэмплов — их можно вернуть в разделе «Экспорт › Резервные копии». Копии только с хитсаундами вообще не трогают мапсет.
help-open-the-hitsounds-rs-wiki = Открыть вики hitsounds-rs
help-layers-body = Соберите аранжировку один раз на Базовом слое — каждая сложность начнёт с неё. Переключитесь на вкладку сложности, чтобы разобрать её проблемы и внести правки только для этой карты.
help-layers-body-keys = Соберите аранжировку один раз на Базовом слое — каждая сложность начнёт с неё. Переключитесь на вкладку сложности, чтобы разобрать её проблемы ({ $next } / { $previous } переключают между ними) и внести правки только для этой карты.

## Справка (F1): Памятка по клавишам и жестам (D-92)

help-sheet-placing-hits = Расстановка ударов
help-sheet-place-a-hit = Поставить удар
help-sheet-click-a-step = Клик по шагу
help-sheet-delete-a-hit = Удалить удар
help-sheet-right-click-it = ПКМ по нему
help-sheet-move-hits = Переместить удары
help-sheet-drag-across-time-or-channels = Перетащить по времени или каналам
help-sheet-select-hits = Выделить удары
help-sheet-drag-a-box = Рамка выделения
help-sheet-add-to-the-selection = Добавить к выделению
help-sheet-place-at-the-playhead = Поставить в позицию курсора
help-sheet-place-pattern = Положить паттерн
help-sheet-delete-the-selection = Удалить выделенное
help-sheet-select-all = Выделить всё
help-sheet-clear-the-selection = Снять выделение
help-sheet-copy-cut-the-selection = Копировать / вырезать
help-sheet-paste-at-the-playhead = Вставить в позицию курсора
help-sheet-tools = Инструменты
help-sheet-select-box-select-only = Выбор: только рамка выделения
help-sheet-select-then-right-click = Выделить их и нажать ПКМ на пустом месте дорожки
help-sheet-draw-place-and-move = Рисование: ставить и двигать
help-sheet-paint-drag-to-fill-every = Кисть: заполнять шаги протяжкой
help-sheet-delete-click-or-drag-over = Ластик: клик или протяжка по ударам
help-sheet-listening = Прослушивание
help-sheet-play-pause = Воспроизведение / пауза
help-sheet-go-to-the-start = В начало
help-sheet-step-one-snap = Назад / вперёд на одну долю сетки (на долю такта при воспроизведении)
help-sheet-previous-next-bookmark = Пред. / след. закладка
help-sheet-bookmark-keys-on-another-keyboard = Клавиши закладок на другой раскладке
help-sheet-rebind-in-app-settings-shortcuts = Переназначьте в «Настройки › Клавиши»
help-sheet-song-or-drum-stem = Песня или дорожка ударных
help-sheet-seek = Перемотка
help-sheet-click-the-ruler-or-waveform = Клик по линейке или волновой форме
help-sheet-step-by-snap-four-steps = Шаг по привязке / четыре шага
help-sheet-step-four-snaps = Назад / вперёд на четыре доли сетки
help-sheet-wheel-shift-wheel = Колесо / { $shift }+колесо
help-sheet-ctrl-click = { $ctrl }+клик
help-sheet-alt-wheel = { $alt }+колесо
help-sheet-ctrl-wheel = { $ctrl }+колесо
help-sheet-zoom-at-the-pointer = Масштаб в точке курсора
help-sheet-change-the-snap-divisor = Изменить делитель привязки
help-sheet-channels = Каналы
help-sheet-mute-solo = Заглушить / соло
help-sheet-click-right-click-the-light = ЛКМ / ПКМ по индикатору
help-sheet-volume = Громкость
help-sheet-volume-steps = Шаг громкости
help-sheet-drag-the-knob = Потянуть регулятор
help-sheet-nudge-a-mixer-level = Подстроить уровень микшера
help-sheet-wheel-over-a-fader = Колесо / { $shift }+колесо над фейдером
help-sheet-rename = Переименовать
help-sheet-double-click-the-name = Двойной клик по названию
help-sheet-double-click-its-bottom-edge = Двойной щелчок по нижнему краю
help-sheet-double-click-its-clip = Двойной щелчок по одному из его клипов
help-sheet-change-priority = Изменить приоритет
help-sheet-drag-the-row-handle = Потянуть за ручку строки
help-sheet-channel-menu = Меню канала
help-sheet-right-click-the-name = ПКМ по названию
help-sheet-scroll-channels = Прокрутить каналы
help-sheet-wheel-over-the-rack = Колесо над стойкой
help-sheet-hit-volume = Громкость ударов
help-sheet-add-a-point = Добавить точку
help-sheet-move-a-point = Переместить точку
help-sheet-move-clip = Сдвинуть / растянуть клип
help-sheet-drag-it = Перетащить её
help-sheet-drag-its-bottom-edge = Перетащить её нижний край в стойке
help-sheet-drag-it-onto-the-header = Перетащить его на заголовок группы
help-sheet-drag-it-or-its-end = Перетащить его / перетащить его конец
help-sheet-switch-ramp-and-step = Переключить плавно / ступенькой
help-sheet-click-a-point = Клик по точке
help-sheet-click-its-header = Щелчок по её заголовку
help-sheet-delete-a-point = Удалить точку
help-sheet-difficulties = Сложности
help-sheet-next-previous-issue = След. / пред. проблема
help-sheet-add-a-hit-on-an = Добавить удар на объект
help-sheet-right-click-the-objects-lane = ПКМ по дорожке «Объекты»
help-sheet-right-click-the-header = ПКМ по заголовку
help-sheet-right-click-the-clips-strip = ПКМ по полосе клипов
help-sheet-mute-or-replace-a-channel = Заглушить или заменить канал
help-sheet-right-click-its-name = ПКМ по его названию
help-sheet-panels-and-files = Панели и файлы
help-sheet-channel-settings = Настройки канала
help-sheet-channel-settings-volume-curve = Настройки канала › Кривая громкости
help-sheet-difficulty-review = Обзор сложности
help-sheet-browser = Браузер
help-sheet-mixer = Микшер
help-sheet-piano-roll = Пиано-ролл
help-sheet-show-or-hide-the-waveform = Показать или скрыть волну
help-sheet-export = Экспорт
help-sheet-command-palette = Палитра команд
help-sheet-new-open-project = Новый / открыть проект
help-sheet-new-group = Поместить канал в новую группу
help-sheet-new-pattern = Новый пустой паттерн
help-sheet-save-close-project = Сохранить / закрыть проект
help-sheet-undo-redo = Отменить / повторить
help-sheet-app-settings = Настройки приложения
help-sheet-interface-scale-larger-smaller = Масштаб крупнее / мельче
help-sheet-interface-scale-100 = Масштаб 100%
help-sheet-this-sheet = Эта памятка
help-sheet-no-key = Не задано
help-sheet-change-any-key-in-app = Любую клавишу можно изменить в «Настройки › Клавиши».
help-sheet-resize-a-row = Изменить высоту строки
help-sheet-reset-a-row = Сбросить высоту строки
help-sheet-groups = Группы
help-sheet-collapse-expand-group = Свернуть или развернуть группу
help-sheet-join-group = Перенести канал в группу
help-sheet-group-menu = Переименовать или разгруппировать
help-sheet-patterns = Паттерны
help-sheet-make-pattern = Сделать паттерн из ударов
help-sheet-in-the-edit-menu = Меню «Правка» или палитра команд
help-sheet-edit-pattern = Изменить паттерн
help-sheet-volume-curve = Кривая громкости канала

## О программе и скрытый бис (D-56)

about-introducing-hitsounds-rs = Представляем hitsounds-rs
about-engineered-for-an-audience-of = Создано для зала из одного зрителя.
about-standing-ovation-from-100-of = БУРНЫЕ ОВАЦИИ СТОЯ ОТ 100% АУДИТОРИИ
about-version = Версия { $version }  ·  Рынок из одного человека

## Карточка отделения ударных (D-72) и кнопки уведомлений

toast-cancelling-separation = Отмена отделения…
toast-separating-drums = Отделение ударных
toast-stop-the-separation-after-the = Остановить отделение после текущего фрагмента
toast-dismiss-message = Закрыть уведомление
toast-restart-now = Перезапустить
toast-whats-new = Что нового
toast-later = Позже
toast-reload = Перезагрузить
toast-apply-what-changed-in-the = Применить изменения из файла. Всё отредактированное в приложении сохранится
toast-review = Проверить
toast-open-the-import-tab-with = Открыть вкладку импорта с настройками связи и посмотреть изменения призраками
toast-restore = Восстановить
toast-open-the-project-with-the = Открыть проект с прежними изменениями. Они останутся несохранёнными до сохранения
toast-discard = Отбросить
toast-throw-the-unsaved-changes-away = Удалить несохранённые изменения. Проект вернётся к последнему сохранению
toast-separate-drum-stem = Отделить ударные
toast-run-drum-separation-on-the = Запустить отделение ударных от песни сейчас (та же кнопка есть в настройках проекта)
toast-not-now = Не сейчас

## Горячие клавиши (D-92): названия действий в меню, палитре и настройках

keys-action-play-pause = Воспроизведение / пауза
keys-action-go-to-start = В начало
keys-action-toggle-monitor = Переключить песню и ударные
keys-action-previous-bookmark = Предыдущая закладка
keys-action-next-bookmark = Следующая закладка
keys-action-seek-back = Назад на одну долю сетки
keys-action-seek-forward = Вперёд на одну долю сетки
keys-action-seek-back-far = Назад на четыре доли сетки
keys-action-seek-forward-far = Вперёд на четыре доли сетки
keys-action-tool-select = Инструмент «Выбор»
keys-action-tool-draw = Инструмент «Рисование»
keys-action-tool-paint = Инструмент «Кисть»
keys-action-tool-delete = Инструмент «Ластик»
keys-action-place-hit = Поставить удар в позицию курсора
keys-action-select-all = Выделить все удары
keys-action-delete-selection = Удалить выделенные удары
keys-action-undo = Отменить
keys-action-redo = Повторить
keys-action-next-issue = Следующая проблема
keys-action-previous-issue = Предыдущая проблема
keys-action-panel-channel = Настройки канала
keys-action-panel-review = Обзор сложности
keys-action-panel-browser = Браузер
keys-action-panel-mixer = Микшер
keys-action-panel-piano = Пиано-ролл
keys-action-group-notes = Сгруппировать ноты в моменты
keys-action-note-up = Поднять выделенные ноты на полутон
keys-action-note-down = Опустить выделенные ноты на полутон
keys-action-octave-up = Поднять выделенные ноты на октаву
keys-action-octave-down = Опустить выделенные ноты на октаву
keys-action-toggle-waveform = Показать или скрыть волновую форму
keys-action-new-project = Новый проект
keys-action-open-project = Открыть проект
keys-action-save = Сохранить проект
keys-action-close-project = Закрыть проект
keys-action-export = Обзор и экспорт
keys-action-palette = Палитра команд
keys-action-settings = Настройки приложения
keys-action-help = Жесты и горячие клавиши
keys-action-scale-up = Увеличить интерфейс
keys-action-scale-down = Уменьшить интерфейс
keys-action-scale-reset = Стандартный масштаб интерфейса

keys-group-playback = Воспроизведение
keys-group-tools = Инструменты
keys-group-editing = Редактирование
keys-group-piano-roll = Пиано-ролл
keys-group-view = Вид
keys-group-app = Приложение

keys-reserved-clipboard = { $copy }, { $cut } и { $paste } всегда отвечают за копирование, вырезание и вставку.
keys-reserved-escape = Esc всегда отменяет и закрывает.
keys-reserved-tab = Tab переключает элементы управления.
keys-reserved-encore = Эта комбинация уже занята.
keys-reserved-macos = Это сочетание зарезервировано macOS.

## Палитра команд, Ctrl+K (D-59)

palette-search-hint = Введите команду
palette-no-match = Команды не найдены.
palette-language = Язык: { $language }
palette-scale-larger = Масштаб интерфейса: крупнее ({ $scale })
palette-scale-smaller = Масштаб интерфейса: мельче ({ $scale })
palette-play = Воспроизвести
palette-pause = Пауза
palette-mute-channels = Заглушить все каналы
palette-unmute-channels = Включить все каналы
palette-mute-music = Выключить музыку
palette-unmute-music = Включить музыку
palette-listen-stem = Слушать дорожку ударных
palette-listen-song = Слушать песню
palette-edit-difficulty = Редактировать сложность: { $difficulty }
palette-go-to-channel = Перейти к каналу: { $channel }
palette-tool = Инструмент: { $tool }
palette-toggle-panel = Показать или скрыть: { $panel }
palette-zoom-in = Приблизить
palette-zoom-out = Отдалить
palette-fit = Показать всю песню
palette-follow = Вкл./выкл. следование за курсором
palette-keep-playhead = Вкл./выкл. фиксацию курсора на месте
palette-select-all = Выделить все удары
palette-copy = Копировать выделенные удары
palette-cut = Вырезать выделенные удары
palette-paste = Вставить удары в позицию курсора
palette-separate = Отделить дорожку ударных от песни
palette-separate-again = Отделить дорожку ударных заново
palette-midi-link-settings = Настройки связи MIDI: { $name }
palette-unlink-midi = Отвязать MIDI: { $name }
palette-app-settings = Настройки приложения
palette-help = Жесты и горячие клавиши
palette-about = О hitsounds-rs
palette-scale-reset = Масштаб интерфейса: 100%
palette-new-project = Новый проект из мапсета
palette-open-project = Открыть проект
palette-new-from-hitsounds = Новый проект из сложности с хитсаундами
palette-new-pattern = Новый паттерн
palette-choose-skin = Выбрать папку скина
palette-add-library = Добавить папку библиотеки сэмплов
palette-rescan-library = Пересканировать папки библиотеки сэмплов
palette-back-to-editor = Вернуться в редактор
palette-save = Сохранить проект
palette-go-to-start = В начало
palette-next-issue = Следующая проблема
palette-previous-issue = Предыдущая проблема
palette-edit-base-layer = Редактировать базовый слой
palette-edit-volume-curve = Изменить кривую громкости: { $channel }
palette-add-channel = Добавить канал
palette-next-bookmark = Следующая закладка
palette-previous-bookmark = Предыдущая закладка
palette-export = Обзор и экспорт
palette-undo = Отменить
palette-redo = Повторить
palette-group-notes = Сгруппировать выделенные ноты в моменты
palette-toggle-waveform = Показать или скрыть волновую форму
palette-project-settings = Настройки проекта
palette-refresh = Обновить из мапсета
palette-change-mapset = Сменить мапсет
palette-cancel-separation = Отменить отделение ударных
palette-import-midi = Импорт MIDI
palette-import-hitsounds = Импорт хитсаундов из сложности
palette-reload-midi = Перезагрузить MIDI
palette-import-stem = Импортировать дорожку ударных
palette-remove-stem = Удалить дорожку ударных
palette-warnings = Показать предупреждения проекта
palette-close-project = Закрыть проект
palette-make-pattern = Сделать паттерн из выделения
palette-collapse-groups = Свернуть все группы
palette-expand-groups = Развернуть все группы
palette-reset-row-heights = Сбросить высоту всех строк
palette-show-clips-strip = Показать полосу клипов
palette-hide-clips-strip = Скрыть полосу клипов

## Выбор мапсета (D-87): Новый проект, Сменить мапсет и Найти мапсет

mapsets-title-create = Новый проект
mapsets-title-change = Сменить мапсет
mapsets-title-relocate = Найти мапсет
mapsets-action-create = Создать проект
mapsets-action-change = Выбрать мапсет
mapsets-action-relocate = Открыть с этим мапсетом
mapsets-action-disabled = Выберите мапсет со сложностью standard или catch
mapsets-subtitle-create = Выберите мапсет для хитсаундинга. Проект сохранится в { $folder }.
mapsets-subtitle-create-ask = Выберите мапсет для хитсаундинга. Далее вы укажете папку проекта.
mapsets-subtitle-change = Каналы, удары и переопределения сохранятся. Настройки сложностей перенесутся по именам файлов.
mapsets-subtitle-relocate = Папка мапсета проекта «{ $project }» не найдена ({ $folder }). Укажите, где она сейчас; сохранение проекта закрепит новый путь.
mapsets-sort-newest = Новые
mapsets-sort-newest-hint = Сначала недавно изменённые
mapsets-sort-artist = Исполнитель
mapsets-sort-artist-hint = По исполнителю, затем по названию
mapsets-sort-title = Название
mapsets-sort-title-hint = По названию, затем по исполнителю
mapsets-search-hint = Поиск по исполнителю, названию, мапперу, сложности или ID
mapsets-empty-folder = В этой папке нет мапсетов. Выберите папку Songs в настройках приложения или укажите папку мапсета вручную.
mapsets-no-match = Мапсеты по запросу «{ $query }» не найдены.
mapsets-count =
    { $count ->
        [one] { $shown } мапсет
        [few] { $shown } мапсета
       *[many] { $shown } мапсетов
    }
mapsets-count-filtered =
    { $count ->
        [one] { $matching } из { $shown } мапсета
       *[other] { $matching } из { $shown } мапсетов
    }
mapsets-refresh = Обновить
mapsets-refresh-hint = Перечитать папку Songs для поиска новых и изменённых мапсетов
mapsets-refresh-busy = Проверка изменений в папке Songs
mapsets-unreadable =
    { $count ->
        [one] Пропущена { $count } нечитаемая папка
        [few] Пропущены { $count } нечитаемые папки
       *[many] Пропущено { $count } нечитаемых папок
    }
mapsets-folder-label = Папка:
mapsets-browse = Выбрать папку…
mapsets-browse-hint = Выбрать папку мапсета в диалоге файлов
mapsets-tag-catch = Catch
mapsets-tag-mania = Только Mania
mapsets-tag-taiko = Только Taiko
mapsets-tag-unusable = Нет standard или catch
mapsets-unusable-hint = hitsounds-rs работает со сложностями standard и catch, а в этом мапсете их нет
mapsets-mapped-by = маппер: { $creator }
mapsets-other-modes =
    { $count ->
        [one] +{ $count } другой режим
        [few] +{ $count } других режима
       *[many] +{ $count } других режимов
    }
mapsets-changed-today = изменён сегодня
mapsets-changed-yesterday = изменён вчера
mapsets-changed-days =
    { $count ->
        [one] изменён { $count } день назад
        [few] изменён { $count } дня назад
       *[many] изменён { $count } дней назад
    }
mapsets-changed-weeks =
    { $count ->
        [one] изменён { $count } неделю назад
        [few] изменён { $count } недели назад
       *[many] изменён { $count } недель назад
    }
mapsets-changed-months =
    { $count ->
        [one] изменён { $count } месяц назад
        [few] изменён { $count } месяца назад
       *[many] изменён { $count } месяцев назад
    }
mapsets-changed-years =
    { $count ->
        [one] изменён { $count } год назад
        [few] изменён { $count } года назад
       *[many] изменён { $count } лет назад
    }
mapsets-no-songs-title = Укажите папку Songs из osu!
mapsets-no-songs-body = { $os ->
    [macos] hitsounds-rs покажет список мапсетов, чтобы вы выбирали их по названию. Приложение osu! в папке «Программы» не найдено, поэтому укажите папку один раз — она сохранится в настройках приложения. Чтобы выбрать папку внутри osu!.app, нажмите Cmd+Shift+G в окне выбора и введите её путь.
    [linux] hitsounds-rs покажет список мапсетов, чтобы вы выбирали их по названию. osu! под Wine не находится автоматически, поэтому один раз укажите папку Songs в его префиксе Wine — она сохранится в настройках приложения.
   *[other] hitsounds-rs покажет список мапсетов, чтобы вы выбирали их по названию. Установка osu! в обычном месте не найдена, поэтому укажите папку один раз — она сохранится в настройках приложения.
}
mapsets-choose-songs = Выбрать папку Songs…
mapsets-scan-checking = Проверка изменений…
mapsets-scan-checking-progress = Проверка изменений… { $done } из { $total }
mapsets-scan-reading = Чтение папки Songs…
mapsets-scan-reading-progress = Чтение папки Songs… { $done } из { $total }
mapsets-scan-failed = Не удалось прочитать папку Songs.

## Экран экспорта (D-52, D-94, D-149, D-160)

export-back = В редактор
export-title = Экспорт хитсаундов
export-error-title = Экспорт требует внимания
export-refresh-preview = Обновить обзор
export-preparing = Подготовка обзора
export-preparing-detail = Проверка сложностей, сэмплов и путей вывода.
export-review = Обзор
export-difficulties =
    { $count ->
        [one] { $count } сложность
        [few] { $count } сложности
       *[many] { $count } сложностей
    }
export-samples =
    { $count ->
        [one] { $count } сэмпл
        [few] { $count } сэмпла
       *[many] { $count } сэмплов
    }
export-base-tag = Базовая сложность хитсаундов
export-blocked = Экспорт заблокирован
export-warnings = Предупреждения ({ $count })
export-empty-edges = Пустые края объектов вернутся к стандартным хитсаундам. Для изменённых сложностей создаются резервные копии.
export-choose-difficulty = Выберите сложность в разделе «Что экспортировать».
export-stats-base =
    { $edges ->
        [one] { $edges } круг
        [few] { $edges } круга
       *[many] { $edges } кругов
    }, по одному на момент базового слоя  ·  { $greenlines ->
        [one] { $greenlines } зелёная линия
        [few] { $greenlines } зелёные линии
       *[many] { $greenlines } зелёных линий
    }
export-stats-changed =
    { $objects ->
        [one] Изменён { $objects } объект
        [few] Изменено { $objects } объекта
       *[many] Изменено { $objects } объектов
    }  ·  { $after ->
        [one] { $before } → { $after } зелёная линия
        [few] { $before } → { $after } зелёные линии
       *[many] { $before } → { $after } зелёных линий
    }
export-stats-changed-removed =
    { $objects ->
        [one] Изменён { $objects } объект
        [few] Изменено { $objects } объекта
       *[many] Изменено { $objects } объектов
    }  ·  { $after ->
        [one] { $before } → { $after } зелёная линия
        [few] { $before } → { $after } зелёные линии
       *[many] { $before } → { $after } зелёных линий
    } (удалено лишних: { $removed })
export-stats-matching = совпало: { $matched }  ·  замена: { $fallback }  ·  заглушено: { $muted }  ·  пусто: { $empty }  ·  без объекта: { $orphaned }
export-stats-sliders =
    { $ticks ->
        [one] { $ticks } свой тик
        [few] { $ticks } своих тика
       *[many] { $ticks } своих тиков
    }  ·  { $bodies ->
        [one] { $bodies } переопределение тела слайдера
        [few] { $bodies } переопределения тела слайдера
       *[many] { $bodies } переопределений тела слайдера
    }
export-hide-comparison = Скрыть сравнение
export-compare = Сравнить .osu
export-generated-samples = Созданные сэмплы ({ $count })
export-skin-samples = Этот экспорт использует сэмплы скина.
export-sample-size =
    { $bytes ->
        [one] { $content }  ·  { $bytes } байт
        [few] { $content }  ·  { $bytes } байта
       *[many] { $content }  ·  { $bytes } байт
    }
export-issue-too-short = Слишком короткий ({ $ms } ms)
export-issue-late-peak = Поздняя атака ({ $ms } ms)
export-issue-silent-not-blank = Тихий сэмпл длиннее 44 байт
export-issue-too-small =
    { $bytes ->
        [one] Меньше 1 КБ ({ $bytes } байт): osu! воспроизведёт его как тишину
        [few] Меньше 1 КБ ({ $bytes } байта): osu! воспроизведёт его как тишину
       *[many] Меньше 1 КБ ({ $bytes } байт): osu! воспроизведёт его как тишину
    }
export-fix-trimmed = Обрезано { $ms } ms начальной тишины
export-fix-padded = Дополнено до { $ms } ms
export-stale-files = Удалить ранее созданные файлы ({ $count })
export-taken-over = Сохранить копии существующих сэмплов мапсета ({ $count })

### Параметры экспорта

export-where = Куда сохранять
export-mode-direct = В папку мапсета
export-mode-direct-help = Обновляет выбранные сложности на месте. Для каждого изменённого файла сначала создаётся резервная копия.
export-mode-copies = Копии только с хитсаундами
export-mode-copies-help = Записывает отдельные файлы .osu и сэмплы в папку проекта. Мапсет не затрагивается.
export-base-only = Только базовые хитсаунды
export-base-only-help-direct = Записывает в мапсет отдельную сложность из кругов с базовыми хитсаундами для Mapping Tools (Hitsound Copier). Снимите флажки со всех сложностей ниже, чтобы записать только её.
export-base-only-help-copies = Записывает в папку экспорта отдельную сложность из кругов с базовыми хитсаундами для Mapping Tools (Hitsound Copier). Снимите флажки со всех сложностей ниже, чтобы записать только её.
export-what = Что экспортировать
export-no-difficulties = В этом проекте пока нет сложностей.
export-file-missing = { $difficulty } (файл отсутствует)
export-what-help = Исключённые сложности не изменяются и сохраняют свои хитсаунды. Тот же переключатель есть в правилах каждой сложности.
export-advanced = Дополнительные параметры
export-sample-files = Файлы сэмплов
export-format-single = Одиночные
export-format-mixed = Смешанные
export-format-help = Одиночные: сэмпл из одного источника. «Как в источнике» копирует файл без изменений, если это WAV или OGG на полной громкости. Смешанные: сэмпл из нескольких источников. Тихие сэмплы всегда записываются как 44-байтовый WAV.
export-ogg-help = Файлы OGG проверяются после кодирования: декодированный звук должен сохранять длину и тайминг.
export-format-source = Как в источнике
export-format-wav16 = WAV 16-бит
export-format-wav-float = WAV 32-бит float
export-format-ogg = OGG Vorbis
export-indices = Индексы сэмплов
export-start-at = Начинать с
export-ticks-start-at = Тики с индекса
export-indices-help = Первый пользовательский индекс сэмплов для ударов и первый индекс для своих тиков слайдеров.
export-allow-growth = Разрешать новые индексы при нехватке
export-mixing = Сведение
export-group-within = Группировка
export-group-help = Удары ближе этого порога смешиваются в один сэмпл.
export-lone-difficulty-set = hitnormal скина (набор сложности)
export-lone-additions-set = hitnormal скина (набор добавок)
export-lone-skin-soft = Из скина: soft-hitnormal
export-lone-skin-normal = Из скина: normal-hitnormal
export-lone-skin-drum = Из скина: drum-hitnormal
export-lone-silent = Тишина
export-checks = Проверки и очистка
export-auto-fix = Исправлять короткие сэмплы и тишину в начале
export-slider-sounds = Звуки слайдеров
export-slider-sounds-help = Стандартные звуки slide, whistle и tick на пользовательских индексах.
export-remove-greenlines = Удалять лишние зелёные линии
export-remove-greenlines-hint = Включая линии самого маппера. SV, kiai и все звуки остаются прежними.
export-take-over = Заменять существующие сэмплы мапсета (с копией)
export-configure = Настроить…
export-configure-hint = Открыть настройки проекта
export-slider-skin-defaults = Из скина
export-slider-skin = скин
export-slider-silent = тишина
export-slider-custom = свой
export-slider-slide = Slide
export-slider-whistle = Whistle
export-slider-tick = Tick
export-slider-part = { $sound }: { $sample }
export-slider-part-per-set = { $sound }: { $sample } (+по наборам)

## Однострочная сводка под свёрнутым заголовком «Дополнительные параметры»

export-summary-defaults = По умолчанию
export-summary-start-index = начальный индекс { $index }
export-summary-ticks-from = тики с { $index }
export-summary-no-new-indices = без новых индексов
export-summary-group-within = группировка { $ms } ms
export-summary-slider-sounds = свои звуки слайдеров
export-summary-auto-fix-off = автоисправление выкл.
export-summary-keeps-greenlines = сохранять лишние зелёные линии
export-summary-replaces-samples = замена сэмплов мапсета

## Кнопка записи (§5.7)

export-write-direct =
    { $count ->
        [one] Сохранить копию и записать { $count } сложность
        [few] Сохранить копию и записать { $count } сложности
       *[many] Сохранить копию и записать { $count } сложностей
    }
export-write-copies =
    { $count ->
        [one] Записать { $count } копию хитсаундов
        [few] Записать { $count } копии хитсаундов
       *[many] Записать { $count } копий хитсаундов
    }
export-write-base-only = Записать базовую сложность хитсаундов
export-write-direct-with-base =
    { $count ->
        [one] Сохранить копию и записать { $count } сложность и базовую
        [few] Сохранить копию и записать { $count } сложности и базовую
       *[many] Сохранить копию и записать { $count } сложностей и базовую
    }
export-write-copies-with-base =
    { $count ->
        [one] Записать { $count } копию хитсаундов и базовую сложность
        [few] Записать { $count } копии хитсаундов и базовую сложность
       *[many] Записать { $count } копий хитсаундов и базовую сложность
    }

## Изменённые строки и завершённый экспорт

export-changed-lines = Изменённые строки · { $difficulty }
export-no-changed-lines = В этой сложности нет изменённых строк.
export-complete = Экспорт завершён
export-complete-counts =
    { $diffs ->
        [one] Записана { $diffs } сложность
        [few] Записаны { $diffs } сложности
       *[many] Записано { $diffs } сложностей
    }  ·  { $samples ->
        [one] записан { $samples } сэмпл
        [few] записано { $samples } сэмпла
       *[many] записано { $samples } сэмплов
    }  ·  { $removed ->
        [one] удалён { $removed } файл
        [few] удалено { $removed } файла
       *[many] удалено { $removed } файлов
    }
export-output-folder = Папка вывода
export-open-output = Открыть папку вывода
export-backup-folder = Папка резервных копий
export-restore-this = Восстановить эту копию…
export-reload-hint = Если osu!stable открыт, нажмите F5 в выборе песен, чтобы перезагрузить мапсет.

## Резервные копии (D-149)

export-backups = Резервные копии
export-backups-count = Резервные копии ({ $count })
export-backups-empty = Прямой экспорт сохраняет копию каждого изменённого файла перед записью — их можно восстановить здесь.
export-older-backups = Старые копии ({ $count })
export-restore = Восстановить…
export-restore-hint = Восстановить эти файлы из резервной копии в мапсет
export-restore-confirm = Восстановить { $files } в мапсет и удалить файлы от более поздних экспортов? Текущие файлы предварительно сохранятся в копию.
export-restore-backup = Восстановить копию
export-backup-more = … и ещё { $count }
export-time-unknown = Время неизвестно
export-time-just-now = только что
export-time-minutes = { $count } мин назад
export-time-hours = { $count } ч назад
export-time-days = { $count } дн назад

## Обновления (D-84, D-128): строка состояния и диалог при закрытии

update-status-idle = Ещё не проверялось.
update-status-checking = Проверка обновлений…
update-status-up-to-date = У вас установлена последняя версия hitsounds-rs { $version }.
update-status-downloading = Скачивание hitsounds-rs { $version }… { $percent } %
update-status-ready = hitsounds-rs { $version } скачана и установится после закрытия приложения.
update-status-available = Вышла hitsounds-rs { $version }. Скачайте её со страницы выпуска.
update-status-failed = Последняя проверка не удалась. { $error }
update-unavailable-source = Сборки из исходного кода не обновляются автоматически.
update-unavailable-folder = hitsounds-rs не удалось найти собственную папку.
update-unavailable-read-only = hitsounds-rs не может записывать в свою папку — скачайте новую версию со страницы релизов.
update-unavailable-download-folder = Нет доступной локальной папки данных для скачивания.
update-error-start = Не удалось запустить проверку обновлений.
update-error-rate-limited = GitHub ограничивает запросы из вашей сети. Попробуйте позже.
update-error-not-found = Страница релизов не найдена.
update-error-unreachable = Не удалось подключиться к GitHub ({ $detail }).
update-error-other = { $detail }
update-error-not-github = Файл релиза находится не на GitHub Releases.
update-error-too-large = Файл релиза неожиданно большой.
update-error-unlisted = Файл релиза отсутствует в подписанном списке контрольных сумм.
update-error-digest = Контрольная сумма GitHub не совпадает с подписанной.
update-error-folder = Не удалось создать папку загрузок: { $detail }
update-error-unsigned = Релиз не подписан, поэтому не был скачан.
update-error-signature = Подпись релиза не совпадает, поэтому он не был скачан.
update-error-key = Ключ проверки обновлений нечитаем.
update-error-download = Ошибка загрузки: { $detail }
update-error-checksum = Контрольная сумма скачанного файла не совпала, файл удалён.
update-error-open = не удалось открыть скачанное обновление ({ $detail }).
update-error-changed = скачанное обновление изменилось после проверки, поэтому было удалено.
update-error-archive-no-exe = в архиве отсутствует { $detail }.
update-error-archive-unreadable = архив нечитаем ({ $detail }).
update-error-archive-folders = архив содержит папки, которых не бывает в портативной сборке.
update-error-archive-name = архив содержит файл с небезопасным именем.
update-error-archive-twice = один и тот же файл встречается в архиве дважды.
update-error-archive-too-large = распакованный архив больше любого допустимого релиза.
update-error-not-put-back = не удалось вернуть на место некоторые файлы: { $detail }. Уберите «.old» в конце их имён в папке hitsounds-rs.
update-exit-title = Обновление hitsounds-rs
update-exit-waiting = hitsounds-rs { $version } установится, когда будут закрыты все окна hitsounds-rs.
update-exit-failed = Не удалось установить hitsounds-rs { $version }: { $error }
update-exit-retry = hitsounds-rs попробует снова при следующем закрытии.
update-exit-not-started = hitsounds-rs { $version } установлен, но не запустился: { $error }

## Диалоги сбоев и запуска (D-75). Сам файл crash.log остаётся на английском.

crash-title = Сбой hitsounds-rs
crash-ending = В hitsounds-rs произошла ошибка, приложение должно закрыться.
crash-ending-dev = В hitsounds-rs произошла ошибка. Эта отладочная сборка продолжит работу, но может вести себя нестабильно.
crash-details = Подробности записаны в { $path }. Приложите этот файл к сообщению об ошибке.
crash-show-in-explorer = Показать файл в Проводнике?
crash-no-log = Не удалось записать файл отчёта о сбое.
startup-error-title = Не удалось запустить hitsounds-rs

## Общее форматирование списков

list-separator = {", "}

## Диалог предупреждений: проект, мапсет и настройки приложения (D-48)

notice-skipped-mode = Пропущен файл { $file } (поддерживаются только osu!standard и osu!catch).
notice-diff-unreadable = Не удалось прочитать { $file }: { $detail }
notice-different-timing = У «{ $difficulty }» другой тайминг. Базовый слой использует красные линии из «{ $reference }».
notice-different-audio = «{ $difficulty }» использует другой аудиофайл. Для прослушивания используется песня из «{ $reference }».
notice-audio-output = Нет звука: { $detail }. Откройте проект заново, чтобы повторить попытку.
notice-no-audio-filename = У эталонной сложности нет читаемого AudioFilename. Предпрослушивание хитсаундов работает отдельно.
notice-song-failed = Песня: { $detail }
notice-stem-failed = Дорожка ударных: { $detail }
notice-length-differs = Длина песни и дорожки ударных различается на { $ms } ms. Проверьте выравнивание дорожки.
notice-live-sync = Автообновление недоступно: { $detail }. Используйте «Обновить из мапсета» для пересканирования.
notice-stem-song-changed = Песня изменилась после отделения дорожки ударных. Отделите её заново в настройках проекта.
notice-stem-drifted = Дорожка ударных не совпадает по длине с песней: старая сборка декодировала песню с пропуском кадров, из-за чего дорожка съезжает. Отделите её заново в настройках проекта.
notice-missing-diff = Сложность «{ $difficulty }» отсутствует или нечитаема. Обновите мапсет после восстановления или уберите её из проекта на её панели сложности или на странице экспорта.
notice-unavailable-keys =
    { $count ->
        [one] { $channel }: { $count } нота требует клавишу, которой больше нет в папке набора. Выберите набор заново в меню канала.
        [few] { $channel }: { $count } ноты требуют клавиши, которых больше нет в папке набора. Выберите набор заново в меню канала.
       *[many] { $channel }: { $count } нот требуют клавиши, которых больше нет в папке набора. Выберите набор заново в меню канала.
    }
notice-untrusted-link = { $path } находится в сетевой папке, которую вы не выбирали в hitsounds-rs, поэтому файл не был открыт. Выберите его снова, чтобы использовать.
notice-link-missing = Файл { $name } отсутствует. Связь сохранена; отвяжите его в меню «Файл», если он удалён навсегда.
notice-link-failed = { $detail }. Повторная попытка произойдёт при изменении файла.
notice-settings-reset = Настройки приложения не удалось прочитать, они сброшены: { $detail }
notice-settings-unreadable = Не удалось прочитать настройки приложения: { $detail }
notice-schema-not-saved = Экспорт выполнен. Осталось сохранить схему индексов: { $detail }

## Обзор экспорта: блокирующие ошибки и предупреждения (D-48)

notice-export-project-inside = папка проекта должна находиться вне мапсета
notice-export-nothing-enabled = не выбрано ни одной сложности для экспорта
notice-export-mapset-unreadable = не удалось прочитать папку мапсета { $dir }: { $detail }
notice-export-not-a-difficulty = { $file } не является читаемой сложностью в мапсете
notice-export-not-utf8 = { $file }: некорректная кодировка UTF-8
notice-export-no-header = { $file }: отсутствует заголовок формата osu!
notice-export-unsupported-mode = { $file }: экспортировать можно только сложности osu!standard и osu!catch (D-04)
notice-export-needs-v14 = { $file }: переопределения тел слайдеров требуют формат карты v14
notice-export-file-failed = { $file }: { $detail }
notice-export-base-no-hits = на базовом слое нет ударов, поэтому нечего записывать в базовую сложность хитсаундов
notice-export-base-foreign = { $file } уже существует в мапсете и был создан не hitsounds-rs. Переименуйте или удалите его, чтобы записать базовую сложность хитсаундов
notice-export-no-base-template = в мапсете нет читаемой сложности, на основе которой можно создать базовую сложность хитсаундов
notice-export-read-back = { $file }: не удалось повторно прочитать записанную сложность
notice-export-slider-interference = { $file }: изменения слайдера конфликтуют с ударом на { $time } ms
notice-export-verification-failed = { $file }: ошибка проверки на { $time } ms: записанный удар не воспроизводит нужные звуки
notice-export-more-failures =
    { $count ->
        [one] { $file }: …и ещё { $count } ошибка проверки
        [few] { $file }: …и ещё { $count } ошибки проверки
       *[many] { $file }: …и ещё { $count } ошибок проверки
    }
notice-export-timing-conflict = { $file }: соседние изменения тайминга конфликтуют на { $time } ms
notice-export-tick-mismatch = { $file }: свой тик на { $time } ms не ссылается на назначенный сэмпл
notice-export-body-mismatch = { $file }: своё тело слайдера на { $time } ms не ссылается на назначенный сэмпл ({ $reason })
notice-export-foreign-sample = { $file } уже существует в мапсете и был создан не hitsounds-rs
notice-export-manifest-read = не удалось прочитать { $path }: { $detail }
notice-export-manifest-invalid = манифест экспорта { $path } нечитаем: { $detail }
notice-export-usage-unknown = Не удалось прочитать { $file }, чтобы определить использование сэмплов. Существующие индексы сохранены.
notice-export-bodies-need-direct = { $file }: круги в копиях хитсаундов хранят звуки краёв и тиков. Настройки тел слайдеров применяются при прямом экспорте.
notice-export-take-over = замена сэмплов мапсета может затронуть сложности, не выбранные для экспорта
notice-export-foreign-hitsounds =
    { $count ->
        [one] в мапсете есть { $count } файл хитсаундов, созданный не hitsounds-rs; его индекс ({ $indices }) пропускается. Неиспользуемые файлы нужно удалить перед рангом или включить «Заменять существующие сэмплы мапсета»
        [few] в мапсете есть { $count } файла хитсаундов, созданных не hitsounds-rs; их индексы ({ $indices }) пропускаются. Неиспользуемые файлы нужно удалить перед рангом или включить «Заменять существующие сэмплы мапсета»
       *[many] в мапсете есть { $count } файлов хитсаундов, созданных не hitsounds-rs; их индексы ({ $indices }) пропускаются. Неиспользуемые файлы нужно удалить перед рангом или включить «Заменять существующие сэмплы мапсета»
    }
notice-export-late-peaks =
    { $count ->
        [one] { $count } файл сэмпла достигает пика позже 5 ms (RC): { $files }
        [few] { $count } файла сэмплов достигают пика позже 5 ms (RC): { $files }
       *[many] { $count } файлов сэмплов достигают пика позже 5 ms (RC): { $files }
    }
notice-export-silent-keys =
    { $count ->
        [one] { $channel }: { $count } нота на клавише без сэмпла в наборе не издаёт звука
        [few] { $channel }: { $count } ноты на клавишах без сэмплов в наборе не издают звука
       *[many] { $channel }: { $count } нот на клавишах без сэмплов в наборе не издают звука
    }
notice-export-silent-no-kit =
    { $count ->
        [one] { $channel }: { $count } нота без выбранного набора или SoundFont не издаёт звука
        [few] { $channel }: { $count } ноты без выбранного набора или SoundFont не издают звука
       *[many] { $channel }: { $count } нот без выбранного набора или SoundFont не издают звука
    }

## Состав сгенерированного файла сэмпла в списке обзора экспорта

notice-source-silence = тишина
notice-source-skin = скин { $file }
notice-source-gain = { $source } { $gain }%
notice-source-copied = { $content } (исходный файл скопирован без изменений)
notice-pattern-needs-hits = Сначала выделите удары каналов сэмплов на базовом слое
notice-pattern-needs-base = Паттерны живут на базовом слое. Сначала переключитесь на него

## Рабочая область редактора: панели (D-61) и инструменты (D-62, D-86)

panel-browser = Браузер
panel-channel = Настройки канала
panel-review = Обзор сложности
panel-mixer = Микшер
panel-piano = Пиано-ролл
panel-short-browser = Браузер
panel-short-channel = Канал
panel-short-review = Обзор
panel-short-mixer = Микшер
panel-short-piano = Пиано
panel-summary-browser = Браузер: поиск и прослушивание сэмплов, перетаскивание на каналы
panel-summary-channel = Настройки канала: сэмпл, слот osu!, громкость и цвет
panel-summary-review = Обзор сложности: проблемы, правила и правки для одной сложности
panel-summary-mixer = Микшер: фейдер громкости для каждого канала
panel-summary-piano = Пиано-ролл: рисование и правка нот инструментального канала
tool-select = Выбор
tool-draw = Рисование
tool-paint = Кисть
tool-delete = Ластик
tool-summary-select = Выбор: выделяйте удары рамкой, чтобы перемещать, копировать или удалять их
tool-summary-draw = Рисование: клик — поставить удар, перетаскивание — переместить
tool-summary-paint = Кисть: протяжка ставит удар на каждом шаге привязки
tool-summary-delete = Ластик: клик или протяжка по ударам удаляет их
edge-circle = Круг
edge-slider-head = Начало слайдера
edge-slider-repeat = Повтор слайдера
edge-slider-end = Конец слайдера
edge-spinner-end = Конец спиннера

## Названия жестов в строке подсказок

key-click = Клик
key-double-click = Двойной клик
key-right-click = ПКМ
key-drag = Перетащить
key-wheel = Колесо
key-alt-wheel = { $alt }+Колесо
key-ctrl-wheel = { $ctrl }+Колесо
key-ctrl-click = { $ctrl }+Клик
key-shift-drag = { $shift }+Перетащить
key-alt-click = { $alt }+Клик
key-paste = { $paste }
key-find = { $find }
key-click-or-drag = Клик или протяжка
key-drag-across = Протяжка
key-release = Отпустить
key-drop-sample = Бросить сэмпл
key-delete-tool = Ластик

## Панель инструментов, транспорт, таймкод (D-159) и полоса слоёв (D-50)

editor-paste-needs-folder = Сначала добавьте папку сэмплов, чтобы вставлять в неё файлы
editor-paste-pick-folder = Сначала выберите папку в Браузере, затем вставьте
editor-rescan = Пересканировать папки сэмплов
editor-add-folder = Добавить папку сэмплов
editor-drop-where = Перетащите сэмплы на канал сэмплов, на «Добавить канал», на тело слайдера или на папку в Браузере
editor-speed = Скорость
editor-speed-hint = Скорость воспроизведения. Замедлите, чтобы расставлять удары на слух
editor-snap = Привязка
editor-snap-hint = Делитель привязки: на сколько шагов делится каждая доля
editor-undo = Отменить
editor-redo = Повторить
editor-export = Экспорт
editor-export-hint = Проверить изменения для мапсета и экспортировать
editor-hide-panel = Скрыть панель
editor-play = Воспроизвести
editor-pause = Пауза
editor-stop = Стоп
editor-stop-hint = Остановить и вернуться в начало
editor-jump = Перейти ко времени
editor-timecode-hint = Позиция в песне (мин:сек) и такт:доля
editor-timecode-wheel = Шаг по привязке на таймлайне
editor-timecode-click = Перейти к метке времени
editor-jump-placeholder = 01:23.456 или b34:2
editor-jump-invalid = Неверный формат времени. Попробуйте 01:23.456, 00:11:272, 11272 или b34:2
editor-editing = Слой
editor-next-issue = К следующей проблеме
editor-previous-issue = К предыдущей проблеме
editor-to-review = Проверить: { $count }
editor-nothing-to-review = Всё проверено
editor-changes-apply-to = Правки здесь относятся только к «{ $difficulty }»
editor-base-plays-everywhere = Удары базового слоя звучат во всех сложностях
editor-base = Базовый
editor-base-hint = Базовый слой: общие хитсаунды для всех сложностей
editor-diff-missing = { $difficulty }: файл .osu отсутствует в папке мапсета
editor-diff-left-out = { $difficulty }: исключена из экспорта
editor-diff-nothing-left = { $difficulty }: проблем не осталось
editor-diff-still-to-review = { $difficulty }: есть объекты или удары для проверки
editor-diff-not-checked = { $difficulty }: ещё не проверена
editor-diff-click = Обзор и правка только этой сложности

## Выбор пресета SoundFont (D-100)

presets-for-channel = для канала «{ $channel }»
presets-for-this-channel = для этого канала
presets-for-new-channel = для нового инструментального канала
presets-for-midi-track = для этой MIDI-дорожки

## Таймлайн (D-61): действия в строке подсказок

canvas-do-add-point = Добавить точку
canvas-do-add-sound = Добавить удар или звук слайдера
canvas-do-add-to-selection = Добавить к выделению
canvas-do-body-sound = Звук тела слайдера
canvas-do-change-snap = Изменить привязку
canvas-do-choose-slide-or-whistle = Выбрать Slide или Whistle
canvas-do-delete = Удалить
canvas-do-delete-hits = Удалить удары
canvas-do-delete-moments = Удалить моменты
canvas-do-delete-point = Удалить точку
canvas-do-move = Переместить
canvas-do-move-point = Переместить точку
canvas-do-move-view = Сдвинуть вид
canvas-do-multi-select = Мультивыбор
canvas-do-open-piano = Открыть пиано-ролл
canvas-do-paint = Заполнять ударами каждый шаг
canvas-do-place-hit = Поставить удар
canvas-do-ramp-or-step = Плавно / ступенькой
canvas-do-seek = Перемотка
canvas-do-select = Выбрать
canvas-do-select-and-seek = Выбрать и перемотать
canvas-do-select-bodies = Выделить тела слайдеров
canvas-do-select-body = Выбрать тело слайдера
canvas-do-select-hits = Выделить удары
canvas-do-select-moments = Выделить моменты
canvas-do-slide-or-whistle = Slide или whistle
canvas-do-step-by-snap = Шаг по привязке
canvas-do-type-value = Ввести значение
canvas-do-zoom = Масштаб
canvas-do-expand-group = Развернуть группу

## Подсказки таймлайна, уведомления и выбор при сбросе на тело слайдера (D-147)

canvas-song-overview = Обзор песни
canvas-guide-hint = Ориентир: объекты другой сложности (только чтение)
canvas-below-last-channel = Ниже последнего канала
canvas-notes-in-piano-roll = { $hover }  ·  Ноты рисуются в пиано-ролле
canvas-volume-at = Громкость { $volume }% на { $time }
canvas-bookmark-at = Закладка на { $time }  ·  Клик — перейти
canvas-guide-object = { $time }  ·  { $object } из «{ $difficulty }»  ·  Клик — перейти
canvas-object-at = { $object } на { $time }
edge-slider-tick = Тик слайдера
canvas-body-skin = скин
canvas-body-silent = тишина
canvas-body-file = файл
canvas-body-default = по умолчанию
canvas-body-file-gain = { $file } { $volume }%
canvas-body-slide = { $set } slide: { $slide }
canvas-body-slide-whistle = { $set } slide: { $slide }, whistle: { $whistle }
canvas-slider-body = Тело слайдера на { $time } ({ $duration } ms)
canvas-slider-body-sounds = Тело слайдера на { $time } ({ $duration } ms)  ·  { $sounds }
canvas-hit-at = { $channel } на { $time }
canvas-hit-at-merged = { $channel } на { $time }  ·  { $merge }
canvas-stacked-mix = смешан в «{ $channel }»
canvas-stacked-drop = пропущен под «{ $channel }»
canvas-no-bookmarks = В этой карте нет закладок
canvas-hits-copied =
    { $count ->
        [one] hitsounds-rs: скопирован { $count } удар
        [few] hitsounds-rs: скопировано { $count } удара
       *[many] hitsounds-rs: скопировано { $count } ударов
    }
canvas-editing-timeline = Таймлайн редактирования
canvas-place-hit-here = Поставить удар здесь
canvas-make-pattern = Сделать паттерн из выделения
canvas-make-pattern-hint = Превратить выделенные удары в многоразовый клип-паттерн. Изменение паттерна обновит все копии.
canvas-sample = сэмпл
canvas-drop-on-body = Назначить { $file } на тело слайдера ({ $time })
canvas-drop-audio-on-body = Назначить аудио на тело слайдера ({ $time })
canvas-drop-audio-kinds = Перетащите файл WAV, OGG, MP3 или FLAC на тело слайдера
canvas-set-file-as =
    { $count ->
        [one] Назначить { $file } для слайдера как:
        [few] Назначить { $file } для { $count } слайдеров как:
       *[many] Назначить { $file } для { $count } слайдеров как:
    }
canvas-slide = Slide
canvas-whistle = Whistle
canvas-cancel = Отмена

## Карточка пустого таймлайна (D-155)

canvas-start-title = Начните собирать хитсаунды
canvas-start-detail = Базовые каналы используют сэмплы скина, пока вы не перетащите на них свои файлы.
canvas-add-starter-kit = Добавить набор ударных
canvas-add-starter-kit-hint = Добавить сразу четыре канала: Kick, Snare, Hat и Finish
canvas-add-blank-channel = Добавить пустой канал
canvas-add-blank-channel-hint = Добавить один пустой канал сэмплов
canvas-import-hitsounds = Импорт хитсаундов…
canvas-import-hitsounds-hint = Разобрать хитсаунды существующей сложности по каналам
canvas-import-midi = Импорт MIDI…
canvas-import-midi-hint = Преобразовать MIDI-файл в каналы и удары

## Типы проблем в «Обзоре сложности» (D-99, D-125, D-134)

issue-empty = Пусто
issue-fallback = Замена
issue-orphaned = Без объекта
issue-tick = Свой тик
issue-missing-key = Нет сэмпла для клавиши
issue-cut-short = Обрезан
issue-sets-merged = Наборы слиты
issue-a-channel = Канал
issue-merge-note = Звучит в наборе { $set } под каналом «{ $channel }»
issue-merged-channel = { $channel } ({ $file })
issue-merge-detail =
    { $count ->
        [one] Канал { $channels } смешан в набор { $set }, потому что «{ $winner }» — самый высокий канал, играющий здесь { $kind ->
                [additions] добавки
               *[hitnormals] hitnormal
            }. Игроки с отключёнными хитсаундами карты услышат звук скина { $set }.
        [few] Каналы { $channels } смешаны в набор { $set }, потому что «{ $winner }» — самый высокий канал, играющий здесь { $kind ->
                [additions] добавки
               *[hitnormals] hitnormal
            }. Игроки с отключёнными хитсаундами карты услышат звук скина { $set }.
       *[many] Каналы { $channels } смешаны в набор { $set }, потому что «{ $winner }» — самый высокий канал, играющий здесь { $kind ->
                [additions] добавки
               *[hitnormals] hitnormal
            }. Игроки с отключёнными хитсаундами карты услышат звук скина { $set }.
    }

## Вкладки правой панели (D-61)

inspector-tab-channel = Канал
inspector-tab-difficulty = Сложность
inspector-tab-midi = Импорт MIDI
inspector-tab-midi-hint = Импорт MIDI: синхронизируйте файл с песней, сопоставьте звуки и импортируйте
inspector-tab-import = Импорт
inspector-tab-import-hint = Импорт хитсаундов: проверьте слоты и порядок звуков, затем импортируйте
inspector-no-channel = Канал не выбран
inspector-no-channel-detail = Канал — это один звук: сэмпл и слот хитсаунда osu!, в который он попадёт. Добавьте канал и кликайте по шагам его строки, чтобы расставлять удары.
inspector-add-channel = Добавить канал

## Обзор сложности (D-158)

review-included = Включена в экспорт
review-left-out = Исключена из экспорта
review-osu-missing = Файл .osu этой сложности отсутствует. Восстановите его и выберите «Инструменты › Обновить из мапсета».
review-how-base-lands = Как базовый слой ложится здесь
review-matched = Совпало
review-matched-hint = Объекты с ударом из базового слоя или этой сложности
review-empty = Пусто
review-empty-hint = Объекты без хитсаунда — звучит стандартный hitnormal
review-fallback = Замена
review-fallback-hint = Объекты без удара, заполненные запасным каналом
review-orphaned = Без объекта
review-orphaned-hint = Удары без объекта под ними в этой сложности — не экспортируются
review-muted-ends = Заглушённые концы
review-muted-ends-hint = Концы слайдеров, заглушённые правилом ниже
review-custom-ticks = Свои тики
review-custom-ticks-hint = Тики слайдеров с собственным сэмплом
review-filter-to = Фильтр проблем: { $kind }
review-stat-none = { $what }. Проблем этого типа нет
review-stat-filter = { $what }. Кликните, чтобы отфильтровать список ниже
review-stat-clear = { $what }. Кликните для фильтрации (повторный клик сбросит)
review-issues = Проблемы  { $count }
review-nothing-left = В этой сложности всё проверено.
review-issues-help = Объекты и удары, требующие внимания. Кликните по пункту, чтобы перейти к нему.
review-previous = Назад
review-next = Далее
review-all-kinds = Все типы
review-no-issues-of-kind = Проблем этого типа нет.
review-selected-object = Выбранный объект
review-selected-object-help = Нажмите ПКМ на дорожке «Объекты», чтобы добавить удар сюда.
review-rules = Правила для этой сложности
review-changes = Изменения относительно базового  { $count }
review-no-changes = Пока нет. Поставьте, переместите или удалите удары в этой сложности, и они появятся здесь.
review-jump-to-change = Перейти к изменению
review-undo-change = Отменить это изменение для сложности
review-on-base = Открыт базовый слой
review-on-base-detail = Удары на базовом слое звучат в каждой сложности везде, где есть объект. Откройте сложность, чтобы увидеть совпадения, заполнить пропуски и внести правки только для неё.
review-no-difficulties = В этом мапсете пока нет сложностей.
review-badge-missing = Нет файла
review-remove-difficulty = Убрать из проекта вместе с правилами и настройками. Отмена вернёт их.
review-remove-this-difficulty = Убрать из проекта
review-badge-clear = Чисто
review-badge-issues =
    { $count ->
        [one] { $count } проблема
        [few] { $count } проблемы
       *[many] { $count } проблем
    }
review-badge-not-checked = Не проверена

## Настройки канала (D-61, D-99, D-100, D-107, D-112)

channel-hitsound-in-osu = Хитсаунд в osu!
channel-exports-as = Экспортируется как { $file }. Строки — наборы сэмплов, столбцы — звуки.
channel-when-stacked = На общих ударах
channel-stacked-keep = Оставить
channel-stacked-drop = Убрать
channel-stacked-mix = Смешать
channel-stacked-keep-hint = Оставить: звучит своим хитсаундом, в наборе самого верхнего канала своего вида
channel-stacked-drop-hint = Убрать: пропускать канал, когда одновременно звучит строка выше
channel-stacked-mix-hint = Смешать: вписать в сэмпл самого верхнего канала (без лишнего whistle или clap)
channel-stacked-keep-help = Там, где звучит и канал выше, этот всё равно добавляет свой хитсаунд, в наборе самого верхнего канала своего вида. Один он играет { $file }.
channel-stacked-drop-help = Там, где звучит и канал выше, этот пропускается. Один он играет { $file }.
channel-stacked-mix-help = Там, где звучит и канал выше, его звук вписывается в пользовательский сэмпл самого верхнего канала, и своего хитсаунда он не ставит, поэтому игроки с отключёнными хитсаундами карты не услышат случайный whistle или clap скина. Может добавить пользовательские индексы. Один он играет { $file }.
channel-stacked-top = Над верхним каналом ничего нет, поэтому он всегда играет свой слот. Опустите его, чтобы задать правило.
channel-level = Уровень
channel-volume = Громкость
channel-level-curve-add = Кривая громкости
channel-level-curve-edit = Изменить кривую громкости
channel-level-curve-hide = Готово
channel-level-curve-hint = Показать кривую громкости этого канала на дорожке громкости ударов: его долю в каждом миксе, в процентах от его громкости
channel-level-curve-remove = Удалить кривую громкости, чтобы канал всё время звучал на своей громкости
channel-level-curve-help = Добавляйте точки на дорожке, как на громкости ударов. Кривая меняет долю этого канала внутри миксов, и каждому новому миксу может понадобиться ещё один пользовательский индекс. Громкость зелёной линии по-прежнему следует громкости ударов.
channel-listening = Прослушивание
channel-mute = Заглушить
channel-solo = Соло
channel-listening-help = Заглушение и соло влияют только на прослушивание. Заглушённый канал всё равно экспортируется.
channel-appearance = Внешний вид
channel-name = Название
channel-colour = Цвет
channel-delete = Удалить канал
channel-delete-hint = Удалить канал и все его удары. Отмена вернёт его обратно
channel-sample = Сэмпл
channel-plays = Звучит
channel-skin-sample-hint = Сэмпл из вашей папки скина
channel-preview = Прослушать
channel-preview-hint = Воспроизвести сэмпл канала один раз
channel-choose-file = Выбрать файл…
channel-choose-file-hint = Выберите аудиофайл или перетащите его из Браузера на канал
channel-use-skin = Взять из скина
channel-use-skin-hint = Убрать свой файл и использовать сэмпл скина для слота ниже
channel-sound = Звук
channel-no-sound = Звук не выбран. Выберите набор кисаундов, перетащите его из Браузера на канал или выберите пресет SoundFont.
channel-missing-keys =
    { $count ->
        [one] { $count } нота стоит на клавише без сэмпла в этом звуке и не будет звучать.
        [few] { $count } ноты стоят на клавишах без сэмплов в этом звуке и не будут звучать.
       *[many] { $count } нот стоят на клавишах без сэмплов в этом звуке и не будут звучать.
    }
channel-change-kit = Сменить набор
channel-kit = Набор
channel-soundfont-preset = Пресет SoundFont
channel-keys = Клавиши
channel-keys-count =
    { $count ->
        [one] { $count } клавиша
        [few] { $count } клавиши
       *[many] { $count } клавиш
    }
channel-keys-lengths =
    { $count ->
        [one] { $count } клавиша
        [few] { $count } клавиши
       *[many] { $count } клавиш
    } · длительностей: { $lengths }
channel-middle-c = До первой октавы
channel-play-middle-c = Прослушать До первой октавы (MIDI 60) в этом наборе
channel-play-nearest-c = В наборе нет До первой октавы. Прослушать ближайшую: { $note } (MIDI { $key })
channel-no-keys = При этой настройке в наборе нет клавиш
channel-middle-c-help = Как файлы набора называют До первой октавы. 88 клавиш от A1 до C9 — это C5 (FL Studio), от A0 до C8 — C4. Смена сдвигает файлы по октавам; ваши ноты остаются на своих клавишах.
channel-midi-numbered = Файлы пронумерованы по MIDI, поэтому настраивать До первой октавы не нужно.
channel-by-note-length = По длине ноты
channel-variant = { $variant } ({ $length } ms)
channel-length = Длина
channel-by-note-length-help = «По длине ноты» выбирает самый короткий вариант не короче самой ноты (или самый длинный).
channel-cut-at-end = Обрезать ноту
channel-cut-at-end-on = Каждая нота останавливается по своей длительности с округлением вверх до 125, 250, 500, 1000, 2000 или 4000 ms и коротким затуханием. Более длинные ноты играют сэмпл целиком.
channel-cut-at-end-off = Каждая нота проигрывает сэмпл до конца независимо от длительности, как обычный хитсаунд в osu!.
channel-soundfont = SoundFont
channel-preset = Пресет
channel-preset-hint = Выбрать другой пресет этого SoundFont
channel-soundfont-not-listed = Добавьте этот SoundFont в настройках приложения, чтобы выбирать другие его пресеты.
channel-render-velocity = Громкость рендера
channel-render-velocity-help = Все ноты рендерятся с этой силой нажатия. Собственная сила нажатия ноты задаёт громкость удара, чтобы не учитываться дважды.
channel-pick-colour = Выбрать цвет
channel-index-cost =
    { $change ->
        [more] { $count ->
            [one] +{ $count } пользовательский индекс ({ $from } → { $to })
            [few] +{ $count } пользовательских индекса ({ $from } → { $to })
           *[other] +{ $count } пользовательских индексов ({ $from } → { $to })
        }
        [fewer] { $count ->
            [one] −{ $count } пользовательский индекс ({ $from } → { $to })
            [few] −{ $count } пользовательских индекса ({ $from } → { $to })
           *[other] −{ $count } пользовательских индексов ({ $from } → { $to })
        }
       *[same] Без лишних пользовательских индексов ({ $to })
    }

## Обзор сложности: правила для одной сложности

rules-export = Экспорт
rules-include = Включить эту сложность
rules-match-within = Допуск совпадения
rules-match-within-help = Максимальное расстояние от удара до объекта, при котором удар считается попавшим на него.
rules-empty-objects = Пустые объекты
rules-project-fallback = Запасной канал проекта
rules-empty-objects-help = Канал для объектов без назначенного удара. Запасной канал проекта задаётся в «Файл › Настройки проекта».
rules-slider-ticks = Тики слайдеров
rules-ticks-leave = Пропуск
rules-ticks-leave-hint = Удары на тиках слайдеров в этой сложности игнорируются
rules-ticks-custom = Свой звук
rules-ticks-custom-hint = Удары на тиках слайдеров становятся пользовательскими сэмплами slidertick
rules-slider-ends = Концы слайдеров
rules-mute-ends = Заглушать концы без удара
rules-mute-ends-help = Конец слайдера заглушается, если на нём нет удара и он попадает на одну из выбранных привязок.
rules-shortest-slider = Мин. длина слайдера
rules-beats-suffix = {" долей"}
rules-spinners = Спиннеры
rules-mute-spinners = Заглушать и концы спиннеров
rules-snaps-to-test = Проверяемые привязки
rules-snaps-invalid = Введите делители привязки через запятую, например 1, 2, 4.
rules-snaps-help = Делители привязки в порядке проверки. Решение принимает первый совпавший.
rules-mute-on = Заглушать на
rules-muted-set = Набор тишины
rules-muted-index = Индекс тишины
rules-set-index = Задать
rules-muted-volume = Громкость тишины
rules-ends-muted-now =
    { $count ->
        [one] Сейчас заглушён { $count } конец
        [few] Сейчас заглушено { $count } конца
       *[many] Сейчас заглушено { $count } концов
    }

## Обзор сложности: выбранное тело слайдера (D-144, D-147, D-148)

body-mixed = Разные
body-project-default = По умолчанию проекта
body-skin-default = Из скина
body-silent-blank = Тишина (пустой)
body-custom-file = Свой файл
body-from-override = переопределение
body-from-project-default = из настроек проекта
body-from-mapset = из мапсета
body-silent-from = Тишина ({ $from })
body-file-from = { $file } ({ $from })
body-file-gain-from = { $file } { $volume }% ({ $from })
body-selected-one = Тело слайдера · { $time }
body-selected-many = Выбрано тел слайдеров: { $count }
body-play-slide = Прослушать sliderslide
body-play-whistle = Прослушать sliderwhistle
body-set-sample = { $set } · { $sample }
body-whistle-sample = Whistle · { $sample }
body-count-custom = своих: { $count }
body-count-silent = тихих: { $count }
body-count-whistle = с whistle: { $count }
body-auto-set = Авто ({ $set })
body-sample-set = Набор сэмплов
body-whistle = Whistle
body-play-whistle-check = Воспроизводить sliderwhistle
body-play-whistle-mixed = Воспроизводить sliderwhistle (разные)
body-play-whistle-in-osu = Воспроизводить sliderwhistle (вкл. в .osu)
body-slide-sample = Сэмпл slide
body-whistle-sample-row = Сэмпл whistle
body-play-sample = Прослушать сэмпл
body-choose = Выбрать…
body-currently = Сейчас: { $sample }
body-clear-override = Сбросить переопределение

## Обзор сложности: список изменений относительно базового слоя

change-removed-channel = Удалённый канал
change-whole-difficulty = вся сложность
change-span = { $start }–{ $end }
change-added = Добавлен { $channel } на { $time }
change-removed = Удалён { $channel } на { $time }
change-muted = Заглушён { $channel }, { $span }
change-replaced = { $channel } звучит как { $other }, { $span }
change-body-whistle-file = whistle: { $file }
change-slider-body = Тело слайдера { $set } { $sounds ->
        [slide-whistle] slide + whistle
       *[slide] slide
    } на { $time }
change-slider-body-files = Тело слайдера { $set } { $sounds ->
        [slide-whistle] slide + whistle
       *[slide] slide
    } ({ $files }) на { $time }

## Стойка каналов (D-61, D-115, D-124): перетаскивание, «Добавить канал» и заголовки дорожек

rail-instrument-no-sample = Инструментальный канал играет набор кисаундов или пресет SoundFont. Перетащите сэмпл на канал сэмплов или «Добавить канал»
rail-drop-into = Отпустите, чтобы загрузить сэмпл в «{ $channel }»
rail-drop-samples-where = Перетащите сэмплы на канал сэмплов или «Добавить канал»
rail-kit-on-add-channel = Перетащите набор на «Добавить канал», чтобы создать инструментальный канал
rail-add-channel = Добавить канал
rail-add-instrument-hint = Добавить инструментальный канал из набора или SoundFont
rail-drop-channel-each = Отпустите, чтобы создать канал для каждого сэмпла
rail-add-channel-hint = Добавить канал. Перетащите сюда сэмпл или набор кисаундов, чтобы создать канал. ПКМ — инструмент
rail-new = нов.
rail-channels = Каналы
rail-priority-hint = Порядок строк задаёт приоритет: при совпадении ударов верхняя строка определяет набор сэмплов. Перетаскивайте строки для сортировки
rail-fit = Вся песня
rail-zoom-in = Приблизить
rail-zoom-out = Отдалить
rail-follow = Следовать за курсором при воспроизведении
rail-show-waveform = Показать волновую форму песни
rail-listen-to = Слушать
rail-stem-waveform = Волновая форма ударных
rail-song-waveform = Волновая форма песни
rail-song = Песня
rail-song-hint = Воспроизводить полную песню за хитсаундами
rail-stem = Стем
rail-stem-hint = Воспроизводить только дорожку ударных за хитсаундами
rail-no-stem-hint = Дорожки ударных ещё нет. Кликните, чтобы отделить ударные от песни или импортировать файл
rail-drum-stem = Дорожка ударных
rail-separating = Отделение ударных…
rail-cancel = Отмена
rail-separate = Отделить ударные от песни
rail-no-runtime = { $os ->
    [windows] Рядом с hitsounds-rs отсутствует ONNX Runtime (onnxruntime.dll).
    [macos] В hitsounds-rs отсутствует ONNX Runtime (libonnxruntime.dylib).
   *[other] Рядом с hitsounds-rs отсутствует ONNX Runtime (libonnxruntime.so).
}
rail-set-up-model = Настроить модель…
rail-set-up-model-hint = Открыть вкладку «Настройка» в настройках приложения, чтобы создать модель ударных
rail-import-stem = Импорт дорожки ударных…
rail-hit-volume = Громкость ударов
rail-level-title = Кривая громкости «{ $channel }»
rail-level-note = Доля в миксе · может добавить индексы
rail-level-done = Готово
rail-level-done-hint = Снова показать громкость ударов
rail-own-curve = Своя кривая сложности
rail-shared-curve = Общая кривая для всех сложностей
rail-use-shared = Общая
rail-use-shared-hint = Убрать отдельную кривую громкости этой сложности и снова использовать общую
rail-guide = Ориентир
rail-guide-off = Выкл.
rail-guide-hint = Ориентир: показывает объекты другой сложности (только чтение) при работе на базовом слое
rail-clips = Клипы
clips-strip = Клипы
clips-strip-hint = Клипы-паттерны повторяют барабанный паттерн по шкале времени. Изменение паттерна обновит все его клипы.
clips-do-place = Положить сюда паттерн
clips-clip-hint = Клип паттерна «{ $pattern }»
clips-clip-overlap-hint = Клип «{ $pattern }». Он перекрывает другой клип, поэтому там их удары смешиваются
clips-do-move = Переместить или растянуть за конец
clips-do-edit = Изменить паттерн
clips-edit-pattern = Изменить паттерн…
clips-edit-named = Изменить «{ $pattern }»…
clips-duplicate = Повторить сразу после
clips-make-unique = Сделать отдельным
clips-copy-name = { $pattern } (копия)
clips-unlink = Превратить в удары
clips-unlink-hint = Убрать клип, но оставить его удары обычными ударами
clips-delete = Удалить клип
clips-place = Положить паттерн
clips-unused = Ещё не положены
clips-delete-named = Удалить «{ $pattern }»
pattern-default-name = Паттерн { $number }
pattern-title = Паттерн
pattern-name = Название
pattern-length = Длина
pattern-beats =
    { $count ->
        [one] { $count } доля
        [few] { $count } доли
       *[other] { $count } долей
    }
pattern-snap = Привязка
pattern-no-channels = Паттерн содержит удары каналов сэмплов. Сначала добавьте канал.
pattern-used-by =
    { $count ->
        [0] Его пока не использует ни один клип. Нажмите ПКМ по полосе клипов, чтобы положить его.
        [one] Используется в { $count } клипе. Изменение здесь изменит его.
        [few] Используется в { $count } клипах. Изменение здесь изменит их все.
       *[other] Используется в { $count } клипах. Изменение здесь изменит их все.
    }
pattern-delete = Удалить паттерн и все его клипы
pattern-cell = { $channel }, доля { $beat }, шаг { $step }
pattern-hidden-steps =
    { $count ->
        [one] { $count } шаг стоит на более мелкой сетке, чем { $snap }, и скрыт. Выберите сетку мельче, чтобы увидеть его.
        [few] { $count } шага стоят на более мелкой сетке, чем { $snap }, и скрыты. Выберите сетку мельче, чтобы увидеть их.
       *[other] { $count } шагов стоят на более мелкой сетке, чем { $snap }, и скрыты. Выберите сетку мельче, чтобы увидеть их.
    }
rail-objects = Объекты
rail-legend-tick = Тик слайдера со своим звуком
rail-legend-empty = Пусто: нет хитсаунда
rail-legend-muted = Заглушённый конец слайдера
rail-legend-fallback = Замена: заполнен запасным каналом
rail-legend-matched = Совпало: на объект попал удар

## Строки стойки каналов: ручка, индикатор, соло, громкость, слот, название

rail-reorder = Переместить «{ $channel }»
rail-reorder-hint = Перетащите, чтобы изменить приоритет. Верхние строки побеждают при совпадении ударов
rail-row-height = Высота строки
rail-row-height-value = Высота строки: { $height } pt
rail-do-resize = Изменить высоту строки
rail-do-reset-height = Вернуть высоту по умолчанию
rail-group-fold = Свернуть «{ $group }»
rail-group-unfold = Развернуть «{ $group }»
rail-group-hint = Группы только скрывают строки: звук, приоритет и экспорт не меняются
rail-group-reorder-hint = Перетащите, чтобы переместить всю группу. Верхние строки побеждают при совпадении ударов
rail-drop-into-group = Отпустите, чтобы переместить канал в «{ $group }»
rail-drop-to-join = Отпустите, чтобы добавить в «{ $group }»
rail-drop-to-leave = Отпустите, чтобы вынести из «{ $group }»
rail-do-fold = Свернуть или развернуть
rail-fold = Свернуть
rail-unfold = Развернуть
rail-ungroup = Разгруппировать
rail-new-group = Поместить в новую группу
rail-new-group-name = Группа { $number }
rail-remove-from-group = Убрать из группы
rail-move-to-group = Переместить в группу
rail-mute-channel = Заглушить «{ $channel }»
rail-muted-hint = Заглушён при прослушивании. На экспорт не влияет
rail-audible = Слышен
rail-do-mute = Заглушить
rail-do-solo = Соло
rail-solo-channel = Соло «{ $channel }»
rail-solo-letter = S
rail-solo-hint = Соло: слушать только этот канал
rail-volume-of = Громкость «{ $channel }»
rail-channel-volume = Громкость канала { $volume }%
rail-do-change = Изменить
rail-do-fine = Точно
rail-do-reset = Сбросить
rail-slot-of = Слот хитсаунда «{ $channel }»
rail-plays-as = Звучит в osu! как { $file }
rail-do-choose-slot = Выбрать набор и звук
rail-do-select = Выбрать
rail-do-rename = Переименовать
rail-do-menu = Меню
rail-merged-label =
    { $count ->
        [one] { $count } удар канала «{ $channel }» слит в другой набор сэмплов
        [few] { $count } удара канала «{ $channel }» слиты в другой набор сэмплов
       *[many] { $count } ударов канала «{ $channel }» слиты в другой набор сэмплов
    }
rail-merged-hint =
    { $count ->
        [one] Наборы слиты: { $count } удар канала «{ $channel }» звучит в наборе более высокого канала
        [few] Наборы слиты: { $count } удара канала «{ $channel }» звучат в наборе более высокого канала
       *[many] Наборы слиты: { $count } ударов канала «{ $channel }» звучат в наборе более высокого канала
    }
rail-do-next = К следующему
rail-no-instrument = Набор или SoundFont не выбран
rail-kit-named = Набор «{ $kit }»
rail-skin-sample = Сэмпл скина
rail-sample = Сэмпл
rail-slot-shared = { $file } · Также используют: { $channels }
rail-slot-help = Строки — наборы сэмплов, столбцы — звуки. Канал экспортируется в этот слот.

## Меню «Добавить канал» (D-115, D-155), меню наборов, SoundFont и контекстное меню канала

rail-sample-channel = Канал сэмплов
rail-instrument-from-kit = Инструмент из набора
rail-instrument-from-soundfont = Инструмент из SoundFont
rail-no-kits = В папках библиотеки нет наборов
rail-choose-folder = Выбрать папку…
kit-keys =
    { $count ->
        [one] { $count } клавиша
        [few] { $count } клавиши
       *[many] { $count } клавиш
    }
kit-keys-range =
    { $count ->
        [one] { $count } клавиша · { $low }–{ $high }
        [few] { $count } клавиши · { $low }–{ $high }
       *[many] { $count } клавиш · { $low }–{ $high }
    }
kit-lengths = { $keys } · длительностей: { $count }
rail-no-soundfonts = SoundFont ещё не добавлены
rail-presets =
    { $count ->
        [one] { $count } пресет
        [few] { $count } пресета
       *[many] { $count } пресетов
    }
rail-add-soundfont = Добавить SoundFont…
rail-preview-sample = Прослушать сэмпл
rail-choose-sample = Выбрать файл сэмпла…
rail-choose-sample-whole = Выбрать снова без обрезки…
rail-choose-sample-whole-hint = Загрузить сэмпл вместе с тишиной, для звука, у которого важны тихое начало или хвост
rail-use-skin-sample = Использовать сэмпл скина
rail-rename = Переименовать
rail-open-piano = Открыть пиано-ролл
rail-move-up = Поднять (выше приоритет)
rail-move-down = Опустить (ниже приоритет)
rail-this-difficulty = сложности
rail-mute-in = Заглушить в «{ $difficulty }»
rail-replace-in = Заменить в «{ $difficulty }» на…
rail-whole-difficulty = Вся сложность
rail-selected-range = Выбранный отрезок  { $start } – { $end }
rail-add-here = Добавить «{ $channel }» сюда
rail-add-another-here = Добавить другой канал сюда
rail-slider-body-sound = Звук тела слайдера
rail-slider-body-at = Тело слайдера на { $time }
rail-selected-slider-bodies = Выбрано тел слайдеров: { $count }
rail-slide = Slide
rail-slide-and-whistle = Slide и whistle
rail-custom-slide = Свой сэмпл slide…
rail-custom-whistle = Свой сэмпл whistle…
rail-silent-slide = Тихий slide
rail-audio-only = Сюда можно перетаскивать только аудиофайлы (WAV, OGG, MP3, FLAC)
rail-one-sample = Канал играет один сэмпл, поэтому «{ $channel }» получил первый. Перетащите несколько файлов на «Добавить канал», чтобы создать канал для каждого
rail-reset-row-height = Сбросить высоту строки
rail-state-drop = На общих ударах: убрать
rail-state-mix = На общих ударах: смешать
rail-state-curve = Есть кривая громкости

## Панель «Браузер» (D-61, D-99, D-114, D-124)

browser-add-folder-first = Сначала добавьте папку сэмплов, затем перетащите на неё файлы для копирования
browser-no-folders = Папки сэмплов не добавлены
browser-no-folders-help = Добавьте папки, где хранятся ваши сэмплы хитсаундов. После этого их можно прослушивать здесь и перетаскивать на каналы.
browser-add-folder = Добавить папку…
browser-search = Поиск сэмплов
browser-help = Щёлкните сэмпл, чтобы прослушать.
browser-preview-selected = Прослушать выбранный сэмпл
browser-load-into = Загрузить в «{ $channel }»
browser-load-into-hint = Заменить сэмпл выбранного канала этим файлом
browser-new-channel = Новый канал
browser-new-channel-hint = Создать канал с этим сэмплом
browser-drop-on-folder = Перетащите файлы на папку, чтобы скопировать их туда
browser-reading = Чтение папок…
browser-no-match = Подходящих сэмплов нет.
browser-drop-into = Отпустите, чтобы скопировать файлы в «{ $folder }»
browser-kit-hint = Набор кисаундов  ·  { $summary }
browser-do-select-open = Выбрать и открыть
browser-do-select = Выбрать
browser-do-use-kit = Использовать набор
browser-do-drop-kit = Бросить на «Добавить канал» или инструмент
browser-do-preview = Прослушать
browser-do-load = Загрузить в выбранный канал
browser-do-drop-sample = Бросить на канал
browser-matches =
    { $count ->
        [one] { $count } совпадение
        [few] { $count } совпадения
        [many] { $count } совпадений
       *[other] { $count } совпадения
    }
browser-scanning =
    { $count ->
        [one] Сканирование… { $count } файл
        [few] Сканирование… { $count } файла
        [many] Сканирование… { $count } файлов
       *[other] Сканирование… { $count } файла
    }
browser-checking = Проверка…
browser-stopped =
    { $count ->
        [one] Остановлено: { $count } файл
        [few] Остановлено: { $count } файла
        [many] Остановлено: { $count } файлов
       *[other] Остановлено: { $count } файла
    }
browser-stop = Остановить сканирование
browser-resume = Сканировать заново
browser-recent = Недавние
browser-favourites = Избранное
browser-show-all = Показать все ({ $count })
browser-add-favourite = Добавить в избранное
browser-remove-favourite = Убрать из избранного
browser-remove-recent = Убрать из недавних
browser-clear-recent = Очистить недавние
browser-search-in = Искать в этой папке
# The search box's chip while a search is kept to one folder.
browser-scope = в { $folder }
browser-clear-scope = Искать во всей библиотеке
browser-show-in-folder = Показать в папке
browser-reveal = { $os ->
    [windows] Показать в Проводнике
    [macos] Показать в Finder
   *[other] Показать в файловом менеджере
}
browser-rescan-folder = Сканировать эту папку заново
browser-remove-folder = Убрать из библиотеки
browser-collapse-all = Свернуть все папки
browser-folder = Папка
browser-folder-files =
    { $count ->
        [one] { $count } аудиофайл
        [few] { $count } аудиофайла
        [many] { $count } аудиофайлов
       *[other] { $count } аудиофайла
    }
browser-do-open = Открыть или закрыть
browser-do-subtree = Открыть или закрыть всё внутри
browser-do-menu = Другие действия
browser-do-paste = Вставить сюда скопированные файлы
browser-preview-kit = Прослушать набор: несколько нот около До первой октавы
browser-use-on = Назначить на «{ $channel }»
browser-use-on-hint = Играть ноты выбранного инструментального канала этим набором
browser-new-instrument = Новый инструмент
browser-new-instrument-hint = Создать инструментальный канал с этим набором

## Микшер (D-61) и уровни прослушивания (D-77)

mixer-empty = Добавьте канал, чтобы увидеть его полосу в микшере.
mixer-fader-of = Фейдер «{ $channel }»
mixer-channel-volume = Громкость «{ $channel }»: { $volume }%
mixer-mute-letter = M
mixer-mute-hint = Заглушить при прослушивании. На экспорт не влияет
mixer-listening = Прослушивание
mixer-all-muted = Все каналы заглушены
mixer-not-exported = Не экспортируется
mixer-listening-hint = Уровни прослушивания, как в настройках громкости osu!. Влияют только на то, что слышите вы
mixer-master = Общая
mixer-music = Музыка
mixer-effects = Эффекты
mixer-level-volume = Громкость: { $level }
mixer-level-value = Значение громкости: { $level }
mixer-level-at = { $level }: { $volume }%
mixer-master-hint = Общая громкость { $volume }%: всё, что вы слышите
mixer-music-hint = Громкость музыки { $volume }%: песня или дорожка ударных
mixer-effects-hint = Громкость эффектов { $volume }%: хитсаунды и предпрослушивание сэмплов
mixer-do-type = Ввести значение
mixer-mute-music = Выкл. музыку
mixer-mute-music-hint = Выключить музыку при прослушивании
mixer-mute-all = Заглушить все
mixer-mute-all-hint = Заглушить все каналы при прослушивании. Их собственные настройки заглушения и соло сохраняются
mixer-at-playhead = под курсором
mixer-hit-volume-hint = Кривая громкости ударов в позиции курсора. Рисуется на дорожке «Громкость ударов» таймлайна

## Дорожки таймлайна (D-44, D-154)

lane-waveform-hidden = Волновая форма скрыта
lane-no-hits = Ударов пока нет. Кликните по шагу, чтобы поставить удар, или нажмите Пробел, чтобы сначала послушать.
lane-no-waveform = Волновая форма недоступна
lane-volume-empty-click = Все удары на полной громкости. Кликните здесь, чтобы добавить точку громкости
lane-volume-empty-ctrl-click = Все удары на полной громкости. { $ctrl }+клик здесь, чтобы добавить точку громкости
lane-guide-off = Ориентир выключен

## Выбор пресета SoundFont (D-116)

presets-title = Выбор пресета
presets-help = { $soundfont } · { $target }. Ноты пресета рендерятся при первом использовании.
presets-search = Поиск по названию или номеру, например piano или 48
presets-not-listed = Этого SoundFont больше нет в настройках приложения.
presets-no-match = Подходящих пресетов нет.
presets-track-program = { $preset }  (программа дорожки)

## Пиано-ролл (D-97, D-106, D-117)

piano-no-sound = Звук не выбран
piano-keysound-kit = Набор кисаундов
piano-named-kit = Набор «{ $kit }»
piano-soundfont-preset = SoundFont { $soundfont } · { $preset }
piano-fold = Свернуть
piano-fold-hint = Свернуть: показать только клавиши, используемые этим каналом
piano-remove-only = { $difficulty }: только удаление моментов
piano-not-heard = не слышно здесь
piano-hollow-hint = Под контурной нотой нет объекта выбранной сложности, поэтому она там не звучит
piano-objects-none = Нет
piano-check-against = Проверка по
piano-check-against-hint = Проверка по: сложность, объекты которой показаны ориентирами. Ноты пишутся один раз для всех сложностей, но звучат только там, где есть объект
piano-key = { $note } (MIDI { $key })
piano-key-no-sample = { $note } (MIDI { $key }): нет сэмпла для этой клавиши
piano-do-play = Сыграть
piano-do-scroll-keys = Прокрутить клавиши
piano-group = Сгруппировать выделенные ноты в моменты
piano-delete-selected = Удалить выделенные ноты
piano-cut-selected = Вырезать выделенные ноты
piano-copy-selected = Копировать выделенные ноты
piano-paste-at-playhead = Вставить ноты в позицию курсора
piano-place-at-playhead = Поставить ноту в позицию курсора
piano-remove-moments = Убрать их моменты здесь
piano-select-all = Выделить все ноты
piano-velocity = Сила нажатия
piano-velocity-value = Сила нажатия { $velocity }%
piano-note-velocity = { $note } на { $time }: { $velocity }%
piano-note = { $note } на { $time }, { $length } ms, { $velocity }%
piano-key-at = { $note } на { $time }
piano-key-at-no-sample = { $note } на { $time }: нет сэмпла для этой клавиши
piano-this-difficulty = этой сложности
piano-edited-on-base = { $difficulty }: ноты редактируются на базовом слое
piano-do-remove-moment = Убрать момент
piano-do-set-velocity = Задать силу
piano-do-draw-line = Провести линию
piano-do-delete-notes = Удалить ноты
piano-do-paint = Ставить ноту на каждый шаг
piano-do-resize = Изменить длину
piano-do-place-note = Поставить ноту
piano-do-select-notes = Выделить ноты
piano-notes-copied =
    { $count ->
        [one] hitsounds-rs: { $count } нота
        [few] hitsounds-rs: { $count } ноты
       *[many] hitsounds-rs: { $count } нот
    }
piano-group-needs-two = Выделите две или более ноты для группировки
piano-nothing-to-group = Нечего группировать
piano-grouped =
    { $notes ->
        [one] Сгруппирована { $notes } нота в { $count ->
            [one] { $count } момент
            [few] { $count } момента
           *[many] { $count } моментов
        }
        [few] Сгруппированы { $notes } ноты в { $count ->
            [one] { $count } момент
            [few] { $count } момента
           *[many] { $count } моментов
        }
       *[many] Сгруппировано { $notes } нот в { $count ->
            [one] { $count } момент
            [few] { $count } момента
           *[many] { $count } моментов
        }
    }
piano-no-instruments = Инструментальных каналов пока нет
piano-no-instruments-help = Инструментальный канал играет ноты из набора кисаундов или пресета SoundFont. Создайте его или импортируйте MIDI-файл:
piano-new-from-kit = Новый инструмент из набора
piano-new-from-soundfont = Новый инструмент из SoundFont
piano-drag-kit-help = Также можно перетащить набор из Браузера на «Добавить канал».
piano-pick-instrument = Выбранный канал играет сэмпл. Выберите инструментальный канал для редактирования нот:
piano-no-notes = Нот пока нет. Кликните инструментом «Рисование», чтобы поставить ноту.
piano-no-notes-diff = В этом канале нет нот. Ноты рисуются на базовом слое.
piano-diff-strip = Ноты редактируются на базовом слое. В «{ $difficulty }» можно только убирать моменты.

## Вкладка «Импорт MIDI» (design.md §12.9–§12.11, D-118)

midi-advanced = Привязка, группировка и громкость
midi-snap-to-grid = Привязывать к сетке долей
midi-snap-to-grid-hint = Каждая нота или аккорд сдвигается к ближайшей доле от 1/1 до 1/16 в пределах допуска
midi-tolerance = Допуск
midi-grouping = Группировка
midi-leniency = Окно
midi-grouping-help = Ноты ближе этого порога объединяются в один момент по времени самой верхней ноты, как при экспорте. Аккорд с небольшим разбросом в ms попадёт на один объект во всех сложностях. 0 отключает группировку.
midi-scale-velocity = Масштабировать до 100 % по самой громкой ноте
midi-velocity-help = Сила нажатия ноты задаёт громкость удара. Удары барабанов сохраняют громкость канала.
midi-see-summary =
    { $count ->
        [one] { $count } предупреждение: см. «Итог» внизу
        [few] { $count } предупреждения: см. «Итог» внизу
       *[many] { $count } предупреждений: см. «Итог» внизу
    }
midi-totals =
    { $channels ->
        [one] { $channels } новый канал
        [few] { $channels } новых канала
       *[many] { $channels } новых каналов
    } · { $hits ->
        [one] { $hits } удар
        [few] { $hits } удара
       *[many] { $hits } ударов
    } · { $notes ->
        [one] { $notes } нота
        [few] { $notes } ноты
       *[many] { $notes } нот
    }
midi-file = Файл
midi-editing-link = Настройка связанного файла. «Применить» перезагрузит его с этими параметрами: обновятся только изменения, ваши правки в приложении сохранятся.
midi-ticks-per-beat = { $count } тиков на долю
midi-smpte = SMPTE { $fps } кадр/с × { $per-frame }
midi-file-info = Формат { $format } · { $tracks ->
        [one] { $tracks } дорожка
        [few] { $tracks } дорожки
       *[many] { $tracks } дорожек
    } · { $notes ->
        [one] { $notes } нота
        [few] { $notes } ноты
       *[many] { $notes } нот
    } · длина { $length }
midi-file-timing = { $tempos ->
        [one] { $tempos } смена темпа
        [few] { $tempos } смены темпа
       *[many] { $tempos } смен темпа
    } · { $signatures ->
        [one] { $signatures } размер
        [few] { $signatures } размера
       *[many] { $signatures } размеров
    } · { $division }
midi-timing = Тайминг
midi-absolute = Абсолютный
midi-absolute-hint = Абсолютный: время берётся из карты темпа самого MIDI — для DAW-проекта, выровненного по песне
midi-map-timing = Тайминг карты
midi-map-timing-hint = Тайминг карты: доли MIDI ложатся на красные линии карты от опорной точки
midi-map-timing-smpte = Для тайминга карты нужны доли, а этот файл размечен в кадрах SMPTE
midi-offset = Смещение
midi-offset-help = Включите песню и подгоняйте смещение, пока ноты не совпадут. Стрелки сдвигают на 1 ms при фокусе поля, с { $shift } — на 10.
midi-align-first-note = Выровнять первую ноту по курсору
midi-anchor = Опорная точка
midi-bar = Такт
midi-beat = доля
midi-on-map-time = Время на карте
midi-set-to-playhead = По курсору
midi-anchor-help = Указанный такт и доля MIDI попадут в это время карты, а каждая следующая четверть станет одной долей красных линий карты.
midi-mapping = Сопоставление
midi-mapping-help = По строке на каждый звук ударных и инструмент. Перетащите сэмпл из Браузера на строку ударных или выберите/перетащите набор на строку инструмента, чтобы новый канал играл его.
midi-saved-mapping = Сохранённая схема
midi-saved-map-none = Нет
midi-save-as = Сохранить как
midi-name-mapping = Название схемы
midi-skip = Пропустить
midi-deleted-channel = Удалённый канал
midi-new-sample-channel = Новый канал сэмплов
midi-notes =
    { $count ->
        [one] { $count } нота
        [few] { $count } ноты
       *[many] { $count } нот
    }
midi-row-info-key = дорожка { $track } · канал { $channel } · клавиша { $low } · сила { $vlow }–{ $vhigh }
midi-row-info-keys = дорожка { $track } · канал { $channel } · клавиши { $low }–{ $high } · сила { $vlow }–{ $vhigh }
midi-instrument-locked = Ноты импортируются на базовый слой. В сложность импортируются только ударные как удары этой сложности.
midi-no-sound = Звук не выбран: выберите набор или SoundFont
midi-as-drums = Считать дорожку ударными
midi-as-drums-hint = Разделить дорожку по одной строке на клавишу, как канал 10
midi-as-instruments = Считать дорожку инструментами
midi-drop-sample-drum = Перетащите сэмпл на строку ударных
midi-drop-kit-instrument = Перетащите набор на строку инструмента
midi-summary = Итог
midi-skipped =
    { $count ->
        [one] Пропущена { $count } нота из исключённых звуков
        [few] Пропущены { $count } ноты из исключённых звуков
       *[many] Пропущено { $count } нот из исключённых звуков
    }
midi-chords-grouped =
    { $count ->
        [one] Сгруппирован { $count } аккорд, макс. разброс { $widest } ms
        [few] Сгруппированы { $count } аккорда, макс. разброс { $widest } ms
       *[many] Сгруппировано { $count } аккордов, макс. разброс { $widest } ms
    }
midi-off-grid =
    { $count ->
        [one] { $count } нота вне сетки оставлена на месте
        [few] { $count } ноты вне сетки оставлены на месте
       *[many] { $count } нот вне сетки оставлены на месте
    }
midi-outside-song =
    { $count ->
        [one] { $count } нота за пределами песни пропущена
        [few] { $count } ноты за пределами песни пропущены
       *[many] { $count } нот за пределами песни пропущены
    }
midi-duplicates-merged =
    { $count ->
        [one] Объединён { $count } дубликат
        [few] Объединены { $count } дубликата
       *[many] Объединено { $count } дубликатов
    }
midi-out-of-range =
    { $count ->
        [one] { $count } нота на клавише без сэмпла в наборе
        [few] { $count } ноты на клавишах без сэмплов в наборе
       *[many] { $count } нот на клавишах без сэмплов в наборе
    }
midi-on-no-object =
    { $count ->
        [one] { $count } момент без объекта в «{ $difficulty }» — не будет слышен там
        [few] { $count } момента без объектов в «{ $difficulty }» — не будут слышны там
       *[many] { $count } моментов без объектов в «{ $difficulty }» — не будут слышны там
    }
midi-custom-indices = Пользовательские индексы: сейчас { $before }, после импорта { $after }
midi-red-line-off-beat = Красная линия на { $time } не попадает в долю
midi-keep-linked = Сохранить связь
midi-link-one-off = Импорт в сложность одноразовый: связь сохраняется только при импорте на базовый слой.
midi-link-reload = При изменении файла приложение предложит перезагрузку только изменившихся мест.
midi-apply = Применить
midi-import = Импорт

## Вкладка «Импорт хитсаундов» (design.md §13, D-138)

hsimport-reason-wrong-set = { $expected } { $sound } пересобран в { $got }
hsimport-reason-missing = здесь не хватает звука
hsimport-reason-extra = здесь звучит лишний звук
hsimport-reason-unmuted = пустой hitnormal пересобирается как hitnormal скина
hsimport-mixes-title = Миксы ({ $count })
hsimport-rebuild-exactly = Точно пересобрано { $matched } из { $total } ударов
hsimport-new-channels =
    { $count ->
        [one] { $count } новый канал
        [few] { $count } новых канала
       *[many] { $count } новых каналов
    }
hsimport-reused = повторно: { $count }
hsimport-hits =
    { $count ->
        [one] { $count } удар
        [few] { $count } удара
       *[many] { $count } ударов
    }
hsimport-overrides =
    { $count ->
        [one] { $count } переопределение
        [few] { $count } переопределения
       *[many] { $count } переопределений
    }
hsimport-slider-bodies =
    { $count ->
        [one] { $count } тело слайдера
        [few] { $count } тела слайдера
       *[many] { $count } тел слайдеров
    }
hsimport-source = Источник
hsimport-choose-osu = Выбрать .osu…
hsimport-mania-layers = слои { $mode }
hsimport-source-help = Смешанные сэмплы разбираются на части: каждый звук становится отдельным каналом на своём слоте, а при экспорте они снова сводятся вместе с добавленными кисаундами.
hsimport-override-diffs = Переопределения других сложностей
hsimport-override-diffs-count = Переопределения других сложностей ({ $count })
hsimport-override-diffs-help = Отметьте уже озвученные сложности, отличия которых от базовой нужно импортировать как переопределения. Неозвученные сложности оставьте снятыми.
hsimport-added = +{ $count } доб.
hsimport-removed = −{ $count } уд.
hsimport-custom-volume = своя громкость
hsimport-matches-base = совпадает с базовой
hsimport-diff-only-channels =
    { $count ->
        [one] Добавлен { $count } канал только для сложностей без базовых ударов (только переопределения)
        [few] Добавлены { $count } канала только для сложностей без базовых ударов (только переопределения)
       *[many] Добавлено { $count } каналов только для сложностей без базовых ударов (только переопределения)
    }
hsimport-home-alone = отдельно { $count }× на { $slot }
hsimport-home-moved = перенесён в { $set } { $count }×
hsimport-home-guessed = предположено: никогда отдельно, { $count }× в миксах { $set }
hsimport-home-skin = звук скина
hsimport-home-chosen = задано вручную
hsimport-sounds = Звуки
hsimport-sounds-help = По строке на звук в порядке стойки: верхний побеждает при слиянии наборов. Измените основной слот, порядок или объедините две строки одного звука.
hsimport-merged-into = «{ $from }» объединён с «{ $into }»
hsimport-play-sound = Прослушать звук
hsimport-lower = Ниже приоритет
hsimport-higher = Выше приоритет
hsimport-keep-place = Существующие каналы остаются на местах, пока не включена опция «Переупорядочить существующие каналы»
hsimport-channel-volume = Громкость канала
hsimport-in-mixes =
    { $count ->
        [one] { $home } · в { $count } миксе
        [few] { $home } · в { $count } миксах
       *[many] { $home } · в { $count } миксах
    }
hsimport-unresolved = Не разобран: в файле есть звук, который не звучал отдельно, поэтому файл остаётся целым
hsimport-off-volume =
    { $count ->
        [one] { $count } удар с другой громкостью в миксе вернётся на { $volume } %
        [few] { $count } удара с другой громкостью в миксе вернутся на { $volume } %
       *[many] { $count } ударов с другой громкостью в миксе вернутся на { $volume } %
    }
hsimport-skin-own-set = Звук скина принадлежит своему набору
hsimport-reused-own-slot = Повторно используемые каналы сохраняют свой слот
hsimport-add-to = Добавить в «{ $channel }»
hsimport-add-to-slot = Добавить в «{ $channel }» ({ $slot })
hsimport-merge-into = Объединить с…
hsimport-mixes-help = Каждый смешанный файл и звуки, на которые он разложен. Прослушайте его рядом с пересборкой, чтобы сравнить.
hsimport-rebuilt = Пересборка
hsimport-rebuilt-hint = Прослушать части, сведённые заново
hsimport-original = Оригинал
hsimport-original-hint = Прослушать исходный файл
hsimport-mix-parts = = { $parts } · остаток { $left } %
hsimport-channel-order = Порядок каналов
hsimport-reorder = Переупорядочить существующие каналы по приоритету импорта
hsimport-reorder-help = Повторно используемый канал сейчас стоит не на месте для импортируемых слияний. Включите эту опцию, чтобы расставить повторные и новые каналы в нужном порядке приоритета, не трогая остальные.
hsimport-replace-volume = Заменить кривую громкости ударов зелёными линиями сложности
hsimport-no-curve = Все удары на 100 %, поэтому кривой нет.
hsimport-no-curve-clears = Все удары на 100 %: замена очистит кривую проекта.
hsimport-volume-points =
    { $count ->
        [one] Зелёные линии создают { $count } точку громкости.
        [few] Зелёные линии создают { $count } точки громкости.
       *[many] Зелёные линии создают { $count } точек громкости.
    }
hsimport-volume-points-replace =
    { $count ->
        [one] Зелёные линии создают { $count } точку громкости. В проекте уже есть кривая.
        [few] Зелёные линии создают { $count } точки громкости. В проекте уже есть кривая.
       *[many] Зелёные линии создают { $count } точек громкости. В проекте уже есть кривая.
    }
hsimport-slider-bodies-title = Тела слайдеров
hsimport-import-bodies = Импортировать свои звуки тел и тиков слайдеров
hsimport-bodies-detail =
    { $count ->
        [one] { $count } тело слайдера ({ $files ->
            [one] { $files } свой файл
            [few] { $files } своих файла
           *[many] { $files } своих файлов
        }) импортируется как переопределение тела слайдера.
        [few] { $count } тела слайдера ({ $files ->
            [one] { $files } свой файл
            [few] { $files } своих файла
           *[many] { $files } своих файлов
        }) импортируются как переопределения тел слайдеров.
       *[many] { $count } тел слайдеров ({ $files ->
            [one] { $files } свой файл
            [few] { $files } своих файла
           *[many] { $files } своих файлов
        }) импортируются как переопределения тел слайдеров.
    }
hsimport-tick-file-detail = Единый файл тика слайдера импортируется в «Настройки проекта › Звуки слайдеров».
hsimport-thresholds = Пороги разделения
hsimport-same-sound = Тот же звук
hsimport-most-left-over = Макс. остаток
hsimport-faintest-part = Самая тихая часть
hsimport-thresholds-help = Два файла считаются одним звуком при этой корреляции и выше. Микс разделяется, только если его части оставляют не больше указанной доли энергии. Изменение порогов перезапускает анализ и сбрасывает выбор выше.
hsimport-guessed =
    { $count ->
        [one] { $count } звук никогда не звучал отдельно; его набор предположен
        [few] { $count } звука никогда не звучали отдельно; их наборы предположены
       *[many] { $count } звуков никогда не звучали отдельно; их наборы предположены
    }
hsimport-kept-whole =
    { $count ->
        [one] { $count } микс оставлен целым: содержит звук, не звучавший отдельно
        [few] { $count } микса оставлены целыми: содержат звуки, не звучавшие отдельно
       *[many] { $count } миксов оставлены целыми: содержат звуки, не звучавшие отдельно
    }
hsimport-off-volume-summary =
    { $count ->
        [one] { $count } удар с другой громкостью в миксе вернётся на громкость своего канала
        [few] { $count } удара с другой громкостью в миксе вернутся на громкость своих каналов
       *[many] { $count } ударов с другой громкостью в миксе вернутся на громкость своих каналов
    }
hsimport-broken =
    { $count ->
        [one] «{ $above }» не может быть выше «{ $below }» везде: { $count } момент
        [few] «{ $above }» не может быть выше «{ $below }» везде: { $count } момента
       *[many] «{ $above }» не может быть выше «{ $below }» везде: { $count } моментов
    }
hsimport-and-more = и ещё { $count }
hsimport-mute-slides = sliderslide пустые на всех индексах слайдеров, поэтому экспорт их заглушит
hsimport-mute-ticks = slidertick пустые на всех индексах слайдеров, поэтому экспорт их заглушит
hsimport-bodies-will-import =
    { $count ->
        [one] { $count } тело слайдера ({ $files ->
            [one] { $files } свой файл
            [few] { $files } своих файла
           *[many] { $files } своих файлов
        }) импортируется как переопределение
        [few] { $count } тела слайдера ({ $files ->
            [one] { $files } свой файл
            [few] { $files } своих файла
           *[many] { $files } своих файлов
        }) импортируются как переопределения
       *[many] { $count } тел слайдеров ({ $files ->
            [one] { $files } свой файл
            [few] { $files } своих файла
           *[many] { $files } своих файлов
        }) импортируются как переопределения
    }
hsimport-ticks-not-imported =
    { $count ->
        [one] Не импортирован { $count } звук тика слайдера (разные сэмплы на тиках)
        [few] Не импортированы { $count } звука тиков слайдеров (разные сэмплы на тиках)
       *[many] Не импортировано { $count } звуков тиков слайдеров (разные сэмплы на тиках)
    }
hsimport-unreadable =
    { $count ->
        [one] Не удалось прочитать { $files }; он не издаёт звука
        [few] Не удалось прочитать { $files }; они не издают звука
       *[many] Не удалось прочитать { $files }; они не издают звука
    }
hsimport-copy-failed =
    { $count ->
        [one] Не удалось скопировать { $files }. Повторите импорт или пропустите этот звук
        [few] Не удалось скопировать { $files }. Повторите импорт или пропустите эти звуки
       *[many] Не удалось скопировать { $files }. Повторите импорт или пропустите эти звуки
    }
hsimport-silent-normals =
    { $count ->
        [one] { $count } удар использовал пустой файл hitnormal и пересобирается с hitnormal скина
        [few] { $count } удара использовали пустой файл hitnormal и пересобираются с hitnormal скина
       *[many] { $count } ударов использовали пустой файл hitnormal и пересобираются с hitnormal скина
    }
hsimport-close =
    { $count ->
        [one] { $count } удар со звуком на другой громкости
        [few] { $count } удара со звуком на другой громкости
       *[many] { $count } ударов со звуком на другой громкости
    }
hsimport-different = Эти удары пересобираются иначе. Наведите для причины; кликните, чтобы перейти:
hsimport-mania-no-check = Ноты osu!mania не являются объектами игровой сложности, поэтому сверять их не с чем.

## Статусы фоновых задач (D-57)

busy-loading-settings = Загрузка настроек
busy-creating-project = Создание проекта
busy-reading-hitsounds = Чтение хитсаундов
busy-splitting-hitsounds = Разбор смешанных хитсаундов
busy-updating-hitsound-import = Обновление импорта хитсаундов
busy-auditioning = Прослушивание сэмпла
busy-importing-hitsounds = Импорт хитсаундов
busy-changing-mapset = Смена мапсета
busy-opening-project = Открытие проекта
busy-closing-project = Закрытие проекта
busy-restoring-recovery = Восстановление изменений
busy-discarding-recovery = Отмена восстановления
busy-closing-app = Закрытие hitsounds-rs
busy-saving-project = Сохранение проекта
busy-refreshing-mapset = Обновление мапсета
busy-updating-skin-folder = Обновление папки скина
busy-updating-songs-folder = Обновление папки Songs
busy-updating-projects-folder = Обновление папки проектов
busy-updating-library-folders = Обновление папок библиотеки
busy-saving-settings = Сохранение настроек
busy-updating-stem = Обновление дорожки ударных
busy-checking-model = Проверка модели ударных
busy-copying-to-library = Копирование в библиотеку
busy-adding-channels = Добавление каналов
busy-writing-model-script = Создание скрипта модели
busy-preparing-separation = Подготовка отделения ударных
busy-updating-fallback = Обновление запасного канала
busy-undoing = Отмена действия
busy-redoing = Повтор действия
busy-switching-monitor = Переключение источника
busy-switching-layer = Переключение слоя
busy-updating-timeline = Обновление таймлайна
busy-adding-channel = Добавление канала
busy-loading-sample = Загрузка сэмпла
busy-loading-kit = Загрузка набора
busy-rendering-sound-font = Рендеринг нот SoundFont
busy-updating-kit = Обновление набора
busy-updating-sound-fonts = Обновление SoundFont
busy-reading-midi = Чтение MIDI-файла
busy-updating-midi-import = Обновление импорта MIDI
busy-saving-midi-map = Сохранение схемы MIDI
busy-checking-midi-links = Проверка связанных MIDI-файлов
busy-reloading-midi = Перезагрузка MIDI
busy-unlinking-midi = Отвязка MIDI
busy-importing-midi = Импорт MIDI
busy-building-export-preview = Подготовка обзора экспорта
busy-comparing-osu-lines = Сравнение строк .osu
busy-writing-export = Запись экспорта
busy-restoring-backup = Восстановление копии

## Воркер проекта: уведомления, ошибки, диалоги файлов и фильтры

worker-reload-done = { $name }: +{ $added } −{ $removed }
worker-reload-offered = { $name } изменился: +{ $added } −{ $removed }
worker-reload-changed = изменено: { $count }
worker-reload-kept =
    { $count ->
        [one] сохранена { $count } отредактированная вами нота
        [few] сохранены { $count } отредактированные вами ноты
       *[many] сохранено { $count } отредактированных вами нот
    }
worker-reload-missing = пропущено на удалённых каналах: { $count }
worker-reload-new-sources =
    { $count ->
        [one] { $count } новый звук требует канал
        [few] { $count } новых звука требуют каналы
       *[many] { $count } новых звуков требуют каналы
    }
worker-map-problems = Схема «{ $name }» не смогла применить всё: { $problems }
worker-part = часть { $number }
worker-playback-busy = Воспроизведение недоступно, пока проект занят.
worker-new-project = Новый проект
worker-dialog-create-project = Создайте проект вне папки мапсета
worker-filter-project = Проект hitsounds-rs
worker-mapset-moved = Мапсет переместился, поэтому проект теперь использует { $folder }. Сохраните, чтобы закрепить путь.
worker-project-created = Проект создан: { $folder }
worker-dialog-mapset = Выберите папку мапсета osu!
worker-dialog-hitsounded-diff = Выберите сложность с хитсаундами
worker-filter-osu = Сложность osu!
worker-dialog-mapset-for-hitsounds = Рядом нет сложностей osu!standard или osu!catch. Выберите мапсет для этих хитсаундов
worker-read-hitsounds = Хитсаунды из «{ $difficulty }» прочитаны. Проверьте звуки на вкладке «Импорт» и нажмите «Импорт».
worker-dialog-change-mapset = Выберите папку мапсета для этого проекта
worker-mapset-changed = Мапсет изменён
worker-dialog-open-project = Открыть проект hitsounds-rs
worker-filter-project-file = Файл проекта
worker-project-opened = Проект открыт
worker-dialog-relocate = Укажите, где сейчас находится мапсет этого проекта
worker-opened-relocated = Проект открыт с новой папкой мапсета. Сохраните, чтобы закрепить путь
worker-project-closed = Проект закрыт
worker-recovery-restored = Несохранённые изменения восстановлены. Сохраните, чтобы закрепить их
worker-recovery-discarded = Несохранённые изменения отброшены
worker-project-saved = Проект сохранён
worker-mapset-refreshed = Мапсет обновлён
worker-skin-set = Папка скина задана
worker-skin-cleared = Папка скина очищена
worker-songs-set = Папка Songs задана
worker-songs-detected = Используется папка Songs из установки osu!
worker-songs-cleared = Папка Songs очищена
worker-projects-set = Папка проектов задана
worker-projects-cleared = Для новых проектов будет запрашиваться папка
worker-library-added = Папка библиотеки добавлена
worker-library-removed = Папка библиотеки удалена
worker-recent-removed = Удалено из недавних проектов
worker-stem-imported = Дорожка ударных импортирована
worker-stem-cleared = Дорожка ударных удалена
worker-model-ready = Модель ударных готова
worker-model-script = { $os ->
    [windows] Нажмите ПКМ на make-drums-model.ps1 и выберите «Выполнить с помощью PowerShell»
   *[other] Откройте Терминал в этой папке и запустите ./make-drums-model.sh
}
worker-model-cleared = Модель ударных очищена
worker-soundfont-added = SoundFont добавлен
worker-soundfont-removed = SoundFont удалён
worker-dialog-skin = Выберите папку сэмплов скина osu!
worker-dialog-songs = Выберите папку Songs из osu!
worker-dialog-projects = Выберите папку для новых проектов
worker-projects-in-songs = Выберите папку проектов вне папки Songs, чтобы файлы проекта не попадали в мапсет.
worker-dialog-library = Добавить папку библиотеки сэмплов
worker-filter-audio = Аудио
worker-dialog-stem = Выберите выровненную дорожку ударных
worker-dialog-model = Выберите модель ударных (.onnx)
worker-filter-onnx = Модель ONNX
worker-no-app-data = hitsounds-rs не удалось найти локальную папку данных приложения
worker-model-script-failed = Не удалось записать скрипт модели: { $detail }
worker-model-missing = Сначала выберите модель ударных в настройках приложения. Её создаёт tools/demucs-export.
worker-stem-separated = Дорожка ударных отделена
worker-stem-reused = Дорожка ударных восстановлена из прошлого отделения этой песни
worker-stem-separated-quieter = Дорожка ударных отделена. Уровень снижен на { $db } дБ для защиты от клиппинга
worker-stem-reused-quieter = Дорожка ударных восстановлена из прошлого отделения. Уровень снижен на { $db } дБ для защиты от клиппинга
worker-channel-name = Канал { $id }
worker-dialog-channel-sample = Выберите сэмпл для канала
worker-dialog-channel-sample-whole = Выберите сэмпл, чтобы загрузить его целиком
worker-channel-gone = Этот канал больше не существует.
worker-dialog-kit = Выберите папку набора кисаундов
worker-kit-loaded =
    { $count ->
        [one] { $count } клавиша из «{ $kit }»
        [few] { $count } клавиши из «{ $kit }»
       *[many] { $count } клавиш из «{ $kit }»
    }
worker-kit-loaded-variants =
    { $count ->
        [one] { $count } клавиша из «{ $kit }» (вариантов длины: { $variants })
        [few] { $count } клавиши из «{ $kit }» (вариантов длины: { $variants })
       *[many] { $count } клавиш из «{ $kit }» (вариантов длины: { $variants })
    }
worker-kit-duplicates =
    { $count ->
        [one] { $loaded }. { $count } файл дублировал уже занятую клавишу
        [few] { $loaded }. { $count } файла дублировали уже занятые клавиши
       *[many] { $loaded }. { $count } файлов дублировали уже занятые клавиши
    }
worker-kit-untrimmed =
    { $count ->
        [one] { $loaded } { $count } клавиша в MP3 или FLAC, поэтому тишина в её начале остаётся.
        [few] { $loaded } { $count } клавиши в MP3 или FLAC, поэтому тишина в их начале остаётся.
       *[other] { $loaded } { $count } клавиш в MP3 или FLAC, поэтому тишина в их начале остаётся.
    }
worker-dialog-midi = Импорт MIDI-файла
worker-map-needs-name = Укажите название схемы.
worker-no-midi-import = Импорт MIDI не открыт.
worker-map-saved = Схема «{ $name }» сохранена
worker-pick-preset-row = Выберите пресет SoundFont для строки инструмента.
worker-no-link-changed = Связанные MIDI-файлы не изменились.
worker-unlinked = Файл { $name } отвязан; его удары сохранены.
worker-dialog-hitsound-import = Импорт хитсаундов из сложности
worker-dialog-soundfont = Добавить SoundFont
worker-not-in-library = Эта папка не входит в библиотеку сэмплов.
worker-choose-audio = Выберите файл WAV, OGG, MP3 или FLAC.
worker-dialog-slider-sample = Выберите сэмпл слайдера
worker-dialog-slider-body-sample = Выберите сэмпл тела слайдера
worker-diff-gone = Эта сложность больше не существует.
worker-diff-not-in-preview = Эта сложность не входит в обзор экспорта.
worker-copied-one = Файл { $file } скопирован в «{ $folder }»
worker-copied-many = Скопировано сэмплов в «{ $folder }»: { $count }
worker-present-one = Уже есть: { $file }
worker-present-many = Уже есть сэмплов: { $count }
worker-skipped-not-audio =
    { $count ->
        [one] Пропущен { $count } неаудиофайл
        [few] Пропущены { $count } неаудиофайла
       *[many] Пропущено { $count } неаудиофайлов
    }
worker-nothing-to-copy = Нечего копировать
worker-no-project = Сначала откройте или создайте проект.
worker-folder-unreadable = Не удалось прочитать папку { $folder }. { $detail }
worker-sample-trimmed = Загружен { $file } (обрезано { $start } мс в начале, { $end } мс в конце)
worker-samples-trimmed =
    { $count ->
        [one] Тишина обрезана у { $count } сэмпла
       *[other] Тишина обрезана у { $count } сэмплов
    }

## Оболочка приложения: фразы запуска (D-56), уведомления, восстановление (D-131), карточка отделения (D-72)

app-startup-stage = Готовим сцену для одного зрителя.
app-startup-front-row = Проверяем первый ряд.
app-startup-audience = Пересчитываем зал.
app-settings-unavailable = Настройки недоступны. Перезапустите hitsounds-rs и попробуйте снова.
app-separation-failed = Не удалось запустить отделение: { $detail }
app-drop-samples-no-project = Сначала откройте проект, затем перетащите сэмплы на канал или в Браузер.
app-separation-cancelled = Отделение отменено
app-separation-preparing = Чтение песни и загрузка модели
app-separation-segment = Фрагмент { $segment } из { $total }
app-separation-segment-soon = Фрагмент { $segment } из { $total } · осталось меньше минуты
app-separation-segment-minutes = Фрагмент { $segment } из { $total } · осталось около { $minutes } мин
app-separation-starting = Запуск
app-separation-writing = Запись и проверка stems/drums.ogg
app-worker-lost = Фоновый процесс проекта остановился. Перезапустите hitsounds-rs, чтобы открывать и сохранять проекты.
app-update-ready = Версия hitsounds-rs { $version } готова. Она установится при закрытии приложения.
app-recovery-offer = hitsounds-rs закрылся с несохранёнными изменениями в «{ $project }». Восстановить их?
app-crash-notice = В прошлый раз hitsounds-rs неожиданно закрылся. Подробности записаны в { $path }. Приложите этот файл к сообщению об ошибке.
app-export-written = Экспорт записан
app-folder-gone = Эта папка больше не существует.
app-file-gone = Этот файл больше не существует.
app-separation-running = Отделение ударных уже запущено.
app-separation-wait = Дождитесь окончания отделения ударных или отмените его.
app-wait-busy = Дождитесь завершения текущего действия.
app-drop-midi-no-project = Сначала откройте проект, затем перетащите в него MIDI-файл.
app-restore-matches = Мапсет уже совпадает с этой резервной копией
app-restored = { $diffs ->
        [0] { $samples ->
            [0] Резервная копия восстановлена
           *[other] Восстановлено из копии: { $samples ->
                [one] { $samples } сэмпл
                [few] { $samples } сэмпла
               *[many] { $samples } сэмплов
            }
        }
       *[other] Восстановлено из копии: { $diffs ->
            [one] { $diffs } сложность
            [few] { $diffs } сложности
           *[many] { $diffs } сложностей
        }{ $samples ->
            [0] {""}
           *[other] {" "}и { $samples ->
                [one] { $samples } сэмпл
                [few] { $samples } сэмпла
               *[many] { $samples } сэмплов
            }
        }
    }{ $removed ->
        [0] {""}
        [one] {" "}(удалён { $removed } созданный файл)
        [few] {" "}(удалено { $removed } созданных файла)
       *[many] {" "}(удалено { $removed } созданных файлов)
    }

## Keysound folding in hitsound import & multi-audio mapset chooser

hsimport-group-keysounds = Объединить найденные кейсаунды в Пиано-ролл ({ $count })
hsimport-group-keysounds-help = Сворачивает тональные кейсаунды на одном слоте в каналы Пиано-ролла вместо создания отдельного сэмпл-канала на каждую клавишу.
hsimport-play-instrument = Прослушать клавиши инструмента
hsimport-include-channel = Включить этот канал в импорт
hsimport-instrument-meta =
    { $keys ->
        [one] { $keys } клавиша
        [few] { $keys } клавиши
       *[many] { $keys } клавиш
    } · { $range } · { $notes ->
        [one] { $notes } нота
        [few] { $notes } ноты
       *[many] { $notes } нот
    }
hsimport-instruments-count =
    { $count ->
        [one] { $count } Пиано-ролл
        [few] { $count } Пиано-ролла
       *[many] { $count } Пиано-роллов
    }
hsimport-overflow-keysounds =
    { $count ->
        [one] { $count } тональный звук остался отдельной строкой (совпадение высоты или малая группа).
        [few] { $count } тональных звука остались отдельными строками (совпадение высоты или малая группа).
       *[many] { $count } тональных звуков остались отдельными строками (совпадение высоты или малая группа).
    }
hsimport-unfold-instrument = Развернуть
hsimport-unfold-instrument-hint = Разделить этот Пиано-ролл обратно на отдельные сэмпл-строки
hsimport-override-keysounds-note = Свёрнутые Пиано-роллы кейсаундов импортируются только в базовый слой. Разверните их, чтобы захватить переопределения по сложностям.
worker-hs-imported-both =
    Импортировано: { $instruments ->
        [one] { $instruments } Пиано-ролл
        [few] { $instruments } Пиано-ролла
       *[many] { $instruments } Пиано-роллов
    } и { $channels ->
        [one] { $channels } канал
        [few] { $channels } канала
       *[many] { $channels } каналов
    }. Дважды щёлкните дорожку инструмента, чтобы открыть Пиано-ролл.
worker-hs-imported-instruments =
    Импортировано: { $instruments ->
        [one] { $instruments } Пиано-ролл
        [few] { $instruments } Пиано-ролла
       *[many] { $instruments } Пиано-роллов
    }. Дважды щёлкните дорожку инструмента, чтобы открыть Пиано-ролл.
worker-project-creation-cancelled = Создание проекта отменено.

dialog-choose-song-audio = Выбор аудио песни
audio-choice-warning = В этом мапсете используется несколько аудиофайлов песни (например, для тренировочных сложностей с изменённым темпом). Выберите аудио и базовый тайминг для проекта.
audio-choice-from-imported = Из импортируемой сложности
audio-choice-most-diffs = В большинстве сложностей
audio-choice-used-by =
    { $count ->
        [one] Используется в { $count } сложности: { $diffs }
        [few] Используется в { $count } сложностях: { $diffs }
       *[many] Используется в { $count } сложностях: { $diffs }
    }
audio-choice-continue = Продолжить
audio-choice-create = Создать проект
audio-choice-combo-item =
    { $count ->
        [one] { $file } ({ $count } сложность)
        [few] { $file } ({ $count } сложности)
       *[many] { $file } ({ $count } сложностей)
    }
project-song-audio = Аудио песни
project-song-audio-help = В этом мапсете используется несколько аудиофайлов песни. Выберите аудио и базовый тайминг для базового слоя; при переключении на другую сложность воспроизводится её собственное аудио.
project-stem-inactive-on-diff = Неактивен для этой сложности (стем сделан для { $ref }, а здесь играет { $diff }).
rail-stem-other-audio-hint = Стем ударных сделан для { $ref }; эта сложность играет { $diff }

# --- v1.5.0 Default hitnormal & Sample shaping ---
project-fallback = Запасной звук
project-default-hitnormal = hitnormal по умолчанию
project-dh-sound = Звук
project-dh-custom = Свой сэмпл…
project-dh-preview = Прослушать hitnormal по умолчанию
project-dh-set = Набор сэмплов
project-dh-set-auto-hint = Звучать в наборе, который сложность даёт объекту
project-dh-volume = Громкость
project-dh-volume-match = Как у удара
project-dh-volume-match-hint = Так же громко, как удар, под которым звучит
project-dh-volume-fixed = Фиксированная
project-dh-volume-fixed-hint = Всегда с этой громкостью
project-dh-layer = Подмешивать и под другие hitnormal
project-dh-layer-hint = Подмешивать и под удары, у которых уже есть канал hitnormal
project-dh-help = osu! всегда воспроизводит hitnormal. Этот звучит под whistle, finish и clap без канала hitnormal, а также на пустых объектах, если выбран запасным.
export-default-hitnormal = hitnormal по умолчанию
export-default-hitnormal-help = Звучит под добавками без канала hitnormal и на пустых объектах, если выбран запасным.
export-dh-match-hit = как у удара
export-dh-layered = и под другими hitnormal
export-summary-default-hitnormal = hitnormal по умолчанию изменён
worker-dialog-default-hitnormal = Выберите hitnormal по умолчанию
channel-fx-file-only = Усиление, обрезка и скорость работают со своими файлами сэмплов.
channel-fx-wave = Обработанный сэмпл
channel-fx-wave-hint = Щёлкните, чтобы прослушать. Перетащите края, чтобы обрезать, а верхний угол — для затухания.
channel-fx-start-handle = Начало обрезки
channel-fx-end-handle = Конец обрезки
channel-fx-fade-handle = Длина затухания
channel-fx-expand = Открыть широкую волну
channel-fx-window = Волна сэмпла · { $name }
channel-fx-peak = Пик { $db } dB
channel-fx-clip = КЛИП +{ $db } dB
channel-fx-soft = МЯГКО +{ $db } dB
channel-fx-length = { $ms } ms
channel-fx-late-peak = Поздний пик (> 5 ms)
channel-fx-late-peak-hint = Атака наступает позже 5 ms, а критерии ранкинга это отмечают. Обрежьте начало.
channel-fx-short = < 25 ms
channel-fx-short-hint = Короче 25 ms, а критерии ранкинга это отмечают. Автоисправление при экспорте дополнит его тишиной.
channel-fx-gain = Усиление
channel-fx-normalize = Нормализовать
channel-fx-normalize-hint = Подобрать усиление так, чтобы пик обрезанного сэмпла был 0 dB
channel-fx-soft-clip = Мягкий клип
channel-fx-soft-clip-hint = Скруглять пики выше 0 dB, а не срезать их
channel-fx-reset = Сбросить
channel-fx-reset-hint = Убрать всю обработку этого сэмпла
channel-fx-trim-speed = Обрезка и скорость
channel-fx-start = Начало
channel-fx-end = Конец
channel-fx-fade = Затухание
channel-fx-anti-click = Нарастание 2 ms
channel-fx-anti-click-hint = Короткое нарастание в начале против щелчков
channel-fx-speed = Скорость
channel-fx-semitones = { $st } пт
channel-fx-keep-pitch = Сохранять высоту
channel-fx-keep-pitch-hint = Меняется длина, а не высота. Атака остаётся как есть.
channel-fx-rendered = Сэмпл обработан, поэтому экспорт создаёт его заново, а не копирует файл как есть.

# --- v1.5.0 Edge auto-scroll & Precise volume ---
key-click-percent = Щелчок по %
mixer-channel-value = Значение громкости: { $channel }
canvas-bubble-type = Двойной щелчок: ввод
rail-set-volume = Задать громкость…
rail-volume-value-of = Значение громкости: { $channel }

# --- v1.5.0 FL-style patterns ---
notice-in-place-locked = Править можно только выделенный отрезок. Нажмите Esc, чтобы закончить правку на месте
notice-pick-a-pattern = Сначала выберите паттерн в списке «Паттерны» Браузера
notice-clips-paste-base = Клипы живут на слое Base. Перейдите на Base, чтобы вставить их
canvas-from-pattern = Из паттерна «{ $pattern }»
clips-do-toggle = Добавить в выделение или убрать
clips-do-clone = Скопировать туда
clips-do-stamp = Поставить активный паттерн
clips-do-paint = Нарисовать активным паттерном
clips-do-box = Выделить клипы
clips-copied =
    { $count ->
        [one] hitsounds-rs: скопирован { $count } клип
        [few] hitsounds-rs: скопировано { $count } клипа
       *[many] hitsounds-rs: скопировано { $count } клипов
    }
clips-active-pattern = Активный паттерн: { $pattern }
clips-active-pattern-hint = Паттерн, который ставит щелчок или рисование на полосе клипов
clips-in-place-banner =
    { $count ->
        [one] Правка «{ $pattern }» (в { $count } клипе)
       *[other] Правка «{ $pattern }» (в { $count } клипах)
    }
clips-in-place-grid = Сетка шагов
clips-in-place-done = Готово ({ $key })
clips-edit-in-place = Править на месте
clips-paste-here = Вставить клипы сюда
pattern-switch = Паттерн
pattern-loop = Цикл
pattern-stop-loop = Стоп
pattern-loop-hint = Играть паттерн по кругу в темпе у курсора. Пробел останавливает
pattern-in-place-hint = Править клип этого паттерна прямо на дорожках таймлайна
pattern-double = ×2
pattern-double-hint = Удвоить длину; шаги повторяются во второй половине
pattern-clear = Очистить
pattern-clear-hint = Убрать все шаги
pattern-mute = Заглушить { $channel }
pattern-solo = Соло { $channel }
browser-tab-samples = Сэмплы
browser-tab-patterns = Паттерны
browser-tab-samples-hint = Библиотека сэмплов
browser-tab-patterns-hint = Паттерны проекта
browser-new-pattern = Новый паттерн
browser-patterns-base-only = Паттерны ставятся на слой Base.
browser-no-patterns = Паттернов пока нет.
browser-loop = Цикл { $pattern }
browser-stop-loop = Остановить цикл { $pattern }
browser-rename-pattern = Переименовать
browser-duplicate-pattern = Повторить паттерн
keys-action-duplicate-clip = Повторить выделенные клипы
palette-duplicate-clip = Повторить выделенные клипы
palette-loop-pattern = Играть активный паттерн по кругу
palette-stop-pattern-loop = Остановить цикл паттерна
menu-duplicate-clip = Повторить клипы
help-sheet-stamp-pattern = Поставить активный паттерн
help-sheet-click-or-paint-the-clips-strip = Щелчок или рисование по полосе клипов
help-sheet-clone-clip = Скопировать клип
help-sheet-duplicate-clip = Повторить клипы сразу после
help-sheet-trim-clip = Подрезать начало клипа
help-sheet-drag-its-left-edge = Тяните его левый край

menu-delete-clips = Удалить выделенные клипы
menu-copy-clips = Копировать выделенные клипы
menu-cut-clips = Вырезать выделенные клипы
help-sheet-volume-entry = Нажмите % под фейдером или щёлкните регулятор правой кнопкой
help-sheet-fine-volume = { $shift }+перетаскивание — точнее · { $shift }+колесо — крупнее шаг
help-sheet-expand-wave = Нажмите стрелку в углу
help-sheet-gain = Перетащите или введите 10–400 %
help-sheet-trim-speed = Разверните для настройки времени, скорости и сохранения высоты тона
help-sheet-pattern-picker = Выбрать паттерн
help-sheet-picker-location = Браузер › Паттерны или список на полосе клипов
help-sheet-clip-select = { $ctrl }+щелчок меняет выделение, инструмент выделения рисует рамку
help-sheet-clip-clipboard = Копировать / вырезать / вставить клипы на Base
help-sheet-in-place = Щёлкните клип правой кнопкой и правьте подсвеченную область. Esc для выхода

## Hitsound templates (D-216)

browser-tab-templates = Шаблоны
browser-tab-templates-hint = Наборы каналов для любых проектов
template-starter-kit = Базовый набор ударных
template-built-in = Встроенные
template-none = Сохранённых шаблонов пока нет.
template-help = Двойной щелчок по шаблону добавит его каналы.
template-search = Поиск шаблонов
template-no-match = Подходящих шаблонов нет.
template-channels =
    { $count ->
        [one] { $count } канал
        [few] { $count } канала
        [many] { $count } каналов
       *[other] { $count } канала
    }
template-samples =
    { $count ->
        [one] { $count } сэмпл
        [few] { $count } сэмпла
        [many] { $count } сэмплов
       *[other] { $count } сэмпла
    }
template-save-setup = Сохранить текущий набор
template-save-as = Сохранить текущий набор как шаблон
template-save-disabled-import = Сначала завершите или отмените импорт
template-save-disabled-empty = Сначала добавьте канал сэмплов
template-save-disabled-instruments = Шаблоны сохраняют только каналы сэмплов
template-open-folder = Открыть папку шаблонов
template-rescan = Перечитать шаблоны
template-expand = Показать каналы: { $template }
template-collapse = Скрыть каналы: { $template }
template-add = Добавить в проект
template-add-hint = Добавить каналы под вашими одним шагом отмены
template-add-layout = Добавить без сэмплов
template-without-samples = Без сэмплов
template-add-layout-hint = Добавить только каналы и группы со звуками скина
# One channel of an open template, from its own menu.
template-add-channel = Добавить канал в проект
template-add-channel-layout = Добавить без сэмпла
# What dragging a template or its channel does, then what letting go of it does.
template-do-drop = Бросить на таймлайн
template-drop = Отпустите, чтобы добавить каналы под вашими
template-drop-channel = Отпустите, чтобы добавить канал под вашими
template-update = Обновить из текущего набора…
template-update-ask =
    { $new ->
        [one] Заменить «{ $template }» ({ $old }) на { $new } канал этого проекта?
        [few] Заменить «{ $template }» ({ $old }) на { $new } канала этого проекта?
        [many] Заменить «{ $template }» ({ $old }) на { $new } каналов этого проекта?
       *[other] Заменить «{ $template }» ({ $old }) на { $new } канала этого проекта?
    }
template-update-yes = Заменить
template-delete = Удалить…
template-delete-ask = Удалить «{ $template }» вместе с сэмплами?
template-delete-yes = Удалить
template-default-hitnormal-hint = Применяется с сэмплами, если в проекте задан hitnormal по умолчанию
template-fallback-hint = Применяется, если в проекте ещё не выбран запасной канал
template-slider-sounds-hint = Применяется с сэмплами, если в проекте заданы звуки слайдеров по умолчанию
template-from = Из шаблона
template-use = Взять шаблон
rail-save-group-template = Сохранить группу как шаблон
palette-add-template = Добавить шаблон: { $template }
palette-save-template = Сохранить набор как шаблон
palette-rescan-templates = Перечитать шаблоны
busy-adding-template = Добавление шаблона
busy-saving-template = Сохранение шаблона
busy-updating-templates = Обновление шаблонов
worker-no-templates-folder = На этом компьютере нет папки данных приложений, где можно хранить шаблоны.
worker-template-added =
    { $count ->
        [one] Добавлен шаблон «{ $template }» ({ $count } канал)
        [few] Добавлен шаблон «{ $template }» ({ $count } канала)
        [many] Добавлен шаблон «{ $template }» ({ $count } каналов)
       *[other] Добавлен шаблон «{ $template }» ({ $count } канала)
    }
worker-template-added-layout =
    { $count ->
        [one] Добавлен шаблон «{ $template }» ({ $count } канал, без сэмплов)
        [few] Добавлен шаблон «{ $template }» ({ $count } канала, без сэмплов)
        [many] Добавлен шаблон «{ $template }» ({ $count } каналов, без сэмплов)
       *[other] Добавлен шаблон «{ $template }» ({ $count } канала, без сэмплов)
    }
worker-template-channel-added = Добавлен канал «{ $channel }» из шаблона «{ $template }»
worker-template-channel-added-layout = Добавлен канал «{ $channel }» из шаблона «{ $template }» (без сэмпла)
worker-template-channel-gone = Этого канала больше нет в шаблоне.
worker-template-hitnormal = Задан hitnormal по умолчанию
worker-template-fallback = Задан запасной канал
worker-template-sliders = Заданы звуки слайдеров
worker-template-saved = Шаблон «{ $template }» сохранён
worker-template-updated = Шаблон «{ $template }» обновлён
worker-template-left-out =
    { $count ->
        [one] Не вошёл { $count } инструментальный канал
        [few] Не вошли { $count } инструментальных канала
        [many] Не вошло { $count } инструментальных каналов
       *[other] Не вошло { $count } инструментального канала
    }
worker-template-deleted = Шаблон «{ $template }» удалён
worker-templates-found = Сохранённых шаблонов: { $count }
worker-templates-skipped = Пропущено нечитаемых: { $count } ({ $names })
help-sheet-template-save = Браузер › Шаблоны или меню «Правка»
help-sheet-template-add = Двойной щелчок или перетащить на таймлайн
help-sheet-template-add-channel = Добавить один канал шаблона
help-sheet-template-open-and-add = Раскройте шаблон и дважды щёлкните канал или перетащите его
help-sheet-template-hear = Прослушать канал шаблона
help-sheet-template-open-and-click = Раскройте шаблон и щёлкните канал
help-sheet-template-change = Переименовать, обновить или удалить шаблон
