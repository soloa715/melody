# Melody privacy policy

_Last updated: 28 December 2026_

Melody is a free, open-source music player. It has no accounts of its own, no ads and no analytics, and its developer runs no servers that receive your data. Your library, playlists, likes, play history and settings are stored on your own devices.

## Google Drive sync

Signing in with Google is optional. If you do, Melody asks for one permission, `drive.appdata`: access to a hidden folder in your Google Drive that only Melody uses. It can't see your other files.

- **What is stored there:** a file for each of your devices with the device's name, your playlists, liked songs, saved online songs, recent play history, and what was playing last.
- **What it is used for:** only for keeping Melody the same on your own devices.
- **Who gets it:** nobody but you and Google, who hosts your Drive. The developer can't read it. It isn't sold, used for ads, or used to train AI models.
- **The sign-in:** kept in Melody's data on your device, and passed to devices you pair with it, so you only sign in once.

Melody's use of information received from Google APIs follows the [Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy), including the Limited Use requirements.

**To stop and delete it:** sign out in Melody under Settings → Your devices, and remove Melody's access in your [Google Account](https://myaccount.google.com/connections). To delete the stored files, open Google Drive on the web, then Settings → Manage apps → Melody → Delete hidden app data.

## Wi-Fi sync

Melody announces its device name on your local network so your devices can find each other. Your library and controls are only shared with devices you pair using a code. This data goes directly between your devices.

## Watch

Melody's watch app gets your playlists, mixes and favorites from your phone through Google Play services, which encrypts them on the way. Both apps keep them on your own devices. On the watch, YouTube gets your searches and the songs you play.

## Other services

Melody contacts other services to do what you ask of it, and they receive what any website does, such as your IP address, plus what the request needs:

- **Search, covers and playback:** Deezer, YouTube, radio and podcast directories and stations get your searches and the songs you open. Deezer also gets the names of the artists you play most, to look for their new releases.
- **Lyrics:** LRCLIB gets the title, artist, album and length of a song.
- **Lyrics translation and Latin letters:** off until you turn them on in Settings → Lyrics. Then Google Translate gets the text of the lyrics you open.
- **Lyrics written by listening:** off until you turn it on. The song is handled on your computer, or sent to the Ollama address you enter. Speech models are downloaded from Hugging Face.
- **Spotify, ListenBrainz, Discord and your own media servers:** only if you set them up.
- **Updates:** GitHub is asked for the newest version of Melody.

Each of them has its own privacy policy.

## Changes and questions

Changes to this policy are published on this page. For questions, open an issue at <https://github.com/soloa715/melody/issues>.
