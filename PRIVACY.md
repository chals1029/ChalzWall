# ChalzWall Privacy Policy

ChalzWall is a local-first Windows live wallpaper engine distributed under the GNU General Public License v3.0 (`GPL-3.0-only`).

- **Zero telemetry or analytics:** ChalzWall does not collect, track, sell, or transmit usage analytics, crash dumps, or personal data to the developer or any third party.
- **Optional update requests:** Automatic checks are enabled by default. ChalzWall checks `api.github.com/repos/chals1029/ChalzWall/releases` shortly after startup and every 6 hours while running. You can disable automatic checks anytime in **Settings → General**. ChalzWall fetches the checksum when it finds a newer release and downloads the executable only when you choose to install.
- **Local video and thumbnails:** ChalzWall starts Media Foundation with `MFSTARTUP_NOSOCKET` and enforces local non-remote drive paths (`GetDriveTypeW`) for video playback, thumbnails, and library existence checks. Windows resolves any symlinks or reparse points you create.
- **Starter wallpaper links:** Clicking a curated free 4K wallpaper link (MotionBgs, Pexels, or Pixabay) opens your default web browser directly; ChalzWall makes zero background requests to those sites.
- **Local storage only:** Your wallpaper library manifest and playback preferences remain on your local Windows machine at `%LOCALAPPDATA%\ChalzWall\config.json`.

For questions or privacy concerns, open an issue at https://github.com/chals1029/ChalzWall/issues.
