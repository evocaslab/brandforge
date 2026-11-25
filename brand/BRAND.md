# Brand book: brandforge

The tool's own brand kit, built and checked by brandforge itself (`brandforge check .`). The name lives in
`brand.config.json` (`product`); to rename, follow the steps in its `$comment`. Source of truth for colours, fonts and
assets: `brand.yaml`.

- [English](#english)
- [Українською](#українською)

## English

**Audience.** Developers and designers who ship an app and want its brand files (tokens, favicons, manifest icons, a
brand book) generated from one file and checked in the gate.

**Positioning.** brandforge builds, checks and specifies an app's brand from one `brand.yaml`. It builds the files (tokens,
icons, favicons, manifest icons, the brand book). It checks them, and a check names what it tested: contrast ratio, font
glyph coverage, file size budget, colour-vision distance. It specifies: it publishes the machine-readable spec (tokens,
asset list, rules) that other tools read. It does not make design choices; it tells you whether yours hold up.

**Mission.** brandforge turns one `brand.yaml` into the files an app needs and proves they hold up, so a brand is a
specification a gate can check and not a PDF nobody reads.

**Vision.** Every product's brand is one source file, generated everywhere and checked on every commit.

**Values.**

1. **One source.** Every brand file comes from `brand.yaml`; nothing is edited by hand.
2. **Checked.** Each claim names its check and its threshold.
3. **Specified.** The brand is published as data other tools read, not only as a picture.
4. **Honest.** What was not verified is reported, never hidden.

**Tagline.** Built. Checked. Specified.

**Voice.** Exact and checkable. Every claim names the check behind it; a number comes with its threshold.

| Do | Do not |
| --- | --- |
| Write "contrast 6.4:1, AA needs 4.5:1" | Write "looks great" or "AI-powered" |
| Name the check and the file it read | Give design advice or taste verdicts |
| Report what was not verified | Hide a skipped check |
| Keep the wordmark lower-case, in the bold weight | Stretch, outline, shadow or recolour the mark |
| Show light and dark side by side | Show only the flattering theme |

**It is not** a logo generator and not design advice.

**Mark.** An anvil with a dark brand swatch on its face and a four-point spark above it, light on the accent tile: a
brand being forged from one source. The swatch is a gapped dark square, so it reads at 16 px as a block on an anvil. The
dark theme swaps the tile to the dark accent and the anvil to the dark ink (the swatch keeps a tile-coloured gap). The
mono version keeps the swatch as an outline. `logo-mark-animated.svg` (about 1.5 KB) heats the swatch and turns the
spark in a 3.2 s loop (1.6 s alternating); CSS only, no scripts, and `prefers-reduced-motion` shows the static mark.

**Colour.** One saturated primary (indigo, `#3F4FD1` light, `#8C98FF` dark) with a contrast-tested pair in each theme.
Flat fills, no gradients, so it prints and passes greyscale. Contrast is checked at AA for every declared pair.

**Type.** Inter (OFL-1.1), Latin and Cyrillic, self-hosted.

## Українською

**Аудиторія.** Розробники й дизайнери, які випускають застосунок і хочуть генерувати файли бренду (токени, фавікони,
іконки маніфесту, брендбук) з одного файлу та перевіряти їх у воротах.

**Позиціювання.** brandforge перевіряє й будує файли бренду застосунку та брендбук з одного `brand.yaml`. Кожна перевірка
називає, що саме перевірено: коефіцієнт контрасту, покриття гліфів шрифту, бюджет розміру файлу, відстань для
дальтоніків. Інструмент не робить дизайнерських виборів, а каже, чи витримують ваші.

**Місія.** brandforge перетворює один `brand.yaml` на файли, потрібні застосунку, і доводить, що вони витримують
перевірку, тож бренд — це специфікація, яку перевіряють ворота, а не PDF, який ніхто не читає.

**Бачення.** Бренд кожного продукту — один вихідний файл, згенерований усюди й перевірений на кожному коміті.

**Цінності.**

1. **Одне джерело.** Усі файли бренду походять із `brand.yaml`; нічого не правимо вручну.
2. **Перевірено.** Кожне твердження називає перевірку і поріг.
3. **Специфіковано.** Бренд публікується як дані, які читають інші інструменти, а не лише як картинка.
4. **Чесно.** Що не перевірено, про це кажемо, а не ховаємо.

**Позиціювання (доповнення).** brandforge будує, перевіряє й специфікує бренд: файли, перевірки та машиночитну
специфікацію (токени, список ресурсів, правила).

**Гасло.** Збудовано. Перевірено. Специфіковано.

**Голос.** Точно й перевірювано. Кожне твердження називає перевірку; число йде разом з порогом.

| Робимо | Не робимо |
| --- | --- |
| Пишемо «контраст 6,4:1, для AA потрібно 4,5:1» | Пишемо «виглядає чудово» чи «на основі ШІ» |
| Називаємо перевірку й файл, який прочитано | Даємо поради з дизайну чи оцінки смаку |
| Повідомляємо, що не перевірено | Ховаємо пропущену перевірку |
| Назва рядковими літерами, жирним накресленням | Розтягуємо, обводимо, додаємо тінь чи міняємо колір знака |
| Показуємо світлу й темну теми поруч | Показуємо лише вигідну тему |

**Це не** генератор логотипів і не порада з дизайну.

**Знак.** Ковадло з темним зразком бренду на поверхні й чотирипроменевою іскрою над ним, світле на плитці акценту:
бренд, викутий з одного джерела. Зразок — темний квадрат з проміжком, тож на 16 px читається як блок на ковадлі. У
темній темі плитка стає темним акцентом, а ковадло темним чорнилом. В одноколірному варіанті зразок лишається
контуром. `logo-mark-animated.svg` (близько 1,5 КБ) розжарює зразок і обертає іскру в циклі 3,2 с; лише CSS, без
скриптів, а `prefers-reduced-motion` показує статичний знак.

**Колір.** Один насичений основний колір (індиго, `#3F4FD1` світлий, `#8C98FF` темний) із перевіреною за контрастом
парою в кожній темі. Суцільні заливки без градієнтів: друкується й тримається в сірій шкалі. Контраст перевірено на AA
для кожної пари.

**Шрифт.** Inter (OFL-1.1), латиниця й кирилиця, свій хостинг.
