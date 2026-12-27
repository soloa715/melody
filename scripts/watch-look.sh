adb install wear/build/outputs/apk/debug/*.apk
adb shell pm grant com.melody.app android.permission.POST_NOTIFICATIONS
s() { adb exec-out screencap -p > $1.png; }
d() { adb shell am start -W -n com.melody.app/com.melody.wear.DemoActivity "$@" > /dev/null; }
stop() { adb shell am force-stop com.melody.app; }
state() { echo "== $1"; adb shell dumpsys media_session | grep -E "state=PlaybackState|description=" | head -4; }
adb shell input keyevent KEYCODE_WAKEUP
# The watch shows "Starting…" over everything for a while after it booted.
for i in $(seq 30); do
  d; sleep 5
  adb shell uiautomator dump /sdcard/u.xml; adb shell cat /sdcard/u.xml > u.xml
  grep -q 'Search' u.xml && break
  sleep 4
done
exec 3>log.txt
s 1home
stop; d --es screen playlist:1; sleep 3; s 2list
stop; d --es screen output; sleep 3; s 3output
stop; d --es screen search --es query "amr\ diab"; sleep 25; s 4search
adb push song.m4a /data/local/tmp/song.m4a; adb shell chmod 644 /data/local/tmp/song.m4a
stop; d --es screen play --es speaker 1 --es file /data/local/tmp/song.m4a; sleep 6; s 5file; state file >&3
adb shell input keyevent KEYCODE_MEDIA_PAUSE; sleep 2; state paused >&3
stop; adb shell pm clear com.melody.app; adb shell pm grant com.melody.app android.permission.POST_NOTIFICATIONS
d --es screen find --es speaker 1; sleep 30; s 6find; state youtube >&3; sleep 5; state youtube5 >&3
stop; d --es screen keep --es speaker 1; sleep 45; s 7keep
adb shell run-as com.melody.app ls -l files/songs files/covers >&3 2>&1
adb logcat -d | grep -E " (E|W|I|F) (Melody|AndroidRuntime|MediaPlayer|MPEG4Extractor|NuPlayer.*)" | cut -c1-260 | tail -60 >&3
