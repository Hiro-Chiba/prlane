# Shared by every recording. See assets/README.md.
Set Shell "bash"
Set FontFamily "FiraCode Nerd Font Mono"
Set LineHeight 1.0
Set LetterSpacing 0
Set Margin 40
Set MarginFill "#070B12"
Set BorderRadius 16
Set WindowBar Colorful
Set Framerate 30
Set CursorBlink false
Set Theme "Catppuccin Mocha"

# Nothing personal: no settings, no home folder, a neutral time zone.
Hide
Type@1ms "export PATH=$PWD/target/release:$PATH PRLANE_HOME=$(mktemp -d) LANG=en_US.UTF-8 LC_ALL=en_US.UTF-8 TZ=UTC COLORTERM=truecolor PS1='$ '; demo() { command prlane demo --merged $1; }; clear"
Enter
Sleep 1s
