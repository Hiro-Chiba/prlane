# Starts the demo and reads the comments on a card before they are answered,
# which happens three seconds after the start.
Output target/recordings/comments.mp4
Set FontSize 24
Set Width 1600
Set Height 840
Set Padding 32
Source assets/tapes/common.tape
# Close to 100 merges, without typing how.
Type@1ms "prlane() { demo 99; }; clear"
Enter
Sleep 300ms
Show
Sleep 400ms
Type@70ms "prlane demo"
Sleep 250ms
Enter
Sleep 1.3s
Enter
Sleep 1.1s
