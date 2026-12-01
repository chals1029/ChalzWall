# ChalzWall Privacy Policy

ChalzWall is a local-first Windows live wallpaper engine distributed under the GNU General Public License v3.0 (`GPL-3.0-only`).

- **Zero telemetry or analytics:** ChalzWall does not collect, track, sell, or transmit usage analytics, crash dumps, or personal data to the developer or any third party.
- **No app network requests:** ChalzWall opens no network sockets itself, starts Media Foundation with `MFSTARTUP_NOSOCKET`, and enforces local non-remote drive paths (`GetDriveTypeW`) for video playback, thumbnails, and library existence checks. (OS-level symlinks or reparse points created by the user remain governed by Windows filesystem resolution.)
- **Local storage only:** Your wallpaper library manifest and playback preferences remain on your local Windows machine at `%LOCALAPPDATA%\ChalzWall\config.json`.

For questions or privacy concerns, open an issue at https://github.com/chals1029/ChalzWall/issues.
