# Сторонние файлы

Сторонних файлов в `game/assets/` нет. Модели, эмблемы, значки и картинки карт собирает
код `tools/assets/`, звуки, боевые кличи и музыку — `tools/audio/`, значок приложения —
`tools/assets/app_icon.py`; всё это собственная работа проекта.

Оркестровые петли (`audio/music/menu`, `map`, `combat_ground`, `combat_void`) — свои ноты из
`tools/audio/orchestra.py`, сыгранные банком инструментов FluidR3 GM. Сам банк в репозиторий
не входит; в петлях звучат его сэмплы, поэтому ниже его уведомление. Шрифт интерфейса — Open Sans, встроенный в Godot
(SIL Open Font License 1.1).

Если сюда добавится сторонний файл, запишите строку: путь, автор, источник, лицензия.

| Файл | Автор | Источник | Лицензия |
|---|---|---|---|
| `audio/music/menu.ogg`, `map.ogg`, `combat_ground.ogg`, `combat_void.ogg` (звучание инструментов) | Frank Wen, банк FluidR3 GM | пакет `fluid-soundfont-gm` (Debian, Ubuntu), исходно musescore.org | MIT |

Уведомление FluidR3 GM: Copyright © 2000-2002, 2008 Frank Wen. Permission is hereby granted,
free of charge, to any person obtaining a copy of this software and associated documentation
files (the "Software"), to deal in the Software without restriction, including without
limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions: The above copyright notice and this permission notice
shall be included in all copies or substantial portions of the Software. THE SOFTWARE IS
PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO
THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO
EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
