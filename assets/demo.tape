# Records assets/demo.gif. See assets/README.md.
Output assets/demo.gif

Set Shell "bash"
Set FontFamily "Menlo"
Set FontSize 15
Set LineHeight 1.0
Set Width 1120
Set Height 540
Set Padding 16
Set Framerate 20
Set Theme { "background": "#0f1117", "foreground": "#e6e6e6", "cursor": "#0f1117" }

# Nothing personal: no settings, no home folder, a neutral time zone.
Hide
Type "export PRLANE_HOME=$(mktemp -d) LANG=en_US.UTF-8 LC_ALL=en_US.UTF-8 TZ=UTC COLORTERM=truecolor; clear; exec target/release/prlane demo --merged 99"
Enter
Sleep 2s
Show
Sleep 15s
