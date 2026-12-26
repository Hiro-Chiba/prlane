# Recordings

Both READMEs show `assets/demo.gif` and `assets/narrow.gif`. Record them again with Python, FFmpeg, and the FiraCode Nerd Font.

```bash
cargo build --release --locked
pip install pyte pillow
python3 assets/record.py
```

| Image | What it shows |
| --- | --- |
| `demo.gif` | Comments beside their code, a failed check, three cards that move, a follow-up, both filters, and a pull request on hold. Then the number of the month in every color. A line below says what happens and which key does it |
| `narrow.gif` | One lane at a time in a side pane, up to the rainbow at 500 merges |

`record.py` runs `prlane demo` in a terminal of its own, plays the output back, and draws each picture itself. A screen recorder kept only 25 pictures a second, so slides looked rough. The steps are at the top of the file. A picture can be held for reading, and time in which nothing moves is left out.

The demo is in English and has made-up data. It runs without settings, a login, or the variables of your shell, and in UTC, so nothing personal can be seen. The recorder also gives the count of merges to begin with, which the typed command leaves out. The demo starts over after 15 seconds, so the steps have to end before that.

The release workflow stops when one of the two is missing, because the READMEs would show a broken image.
