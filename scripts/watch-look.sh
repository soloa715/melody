adb install wear/build/outputs/apk/debug/*.apk
s() { adb exec-out screencap -p > $1.png; }
D="am start -n com.melody.app/com.melody.wear.DemoActivity"
adb shell input keyevent KEYCODE_WAKEUP
# The watch shows "Starting…" over everything for a while after it booted.
for i in $(seq 30); do
  adb shell $D; sleep 6
  adb shell uiautomator dump /sdcard/u.xml; adb shell cat /sdcard/u.xml > u.xml
  grep -q 'content-desc="Volume"' u.xml && break
  sleep 4
done
s player
adb shell $D --es screen lists; sleep 5; s lists
adb shell am force-stop com.melody.app; adb shell $D; sleep 8
adb shell wm size
adb shell uiautomator dump /sdcard/u.xml; adb shell cat /sdcard/u.xml > u.xml
b=$(grep -o 'content-desc="Volume"[^>]*bounds="[^"]*"' u.xml | grep -o '\[[0-9,]*\]' | tr -d '[]' | tr '\n' ' ' | tr ',' ' ')
set -- $b; adb shell input tap $((($1+$3)/2)) $((($2+$4)/2)); sleep 1; s volume
adb shell am force-stop com.melody.app
adb shell am start -W -n com.melody.app/com.melody.wear.PlayerActivity > log.txt
sleep 20; s alone
adb logcat -d | grep -E "AndroidRuntime: |FATAL|ANR|Displayed com.melody|[WEI] Melody" | cut -c1-200 | tail -20 >> log.txt; echo "end" >> log.txt
