Auren {version} ({commit}), a web browser for Windows.

START
  Unzip the folder anywhere and run auren.exe. Nothing is installed that way.
  To install it for your account, with an entry in Start and in Windows' list of browsers:
    powershell -ExecutionPolicy Bypass -File install.ps1
  It never makes itself the default browser; that is yours to choose in Windows' settings.

NOT SIGNED
  This build carries no signature, so Windows cannot say who made it and may ask before starting it. Nobody outside
  has audited it. SHA256SUMS.txt lists every file. In this folder, this names each one that differs:
    Get-Content SHA256SUMS.txt | ForEach-Object { $h, $f = $_ -split '  '; if ((Get-FileHash $f).Hash -ne $h) { $f } }
  That finds a damaged copy. It proves nothing about who made it, since whoever changes a file can change the list.

NEEDS
  Windows 11 on a 64-bit Intel or AMD processor, with the Microsoft Edge WebView2 Runtime. It
  comes with Windows 11. Without it Auren opens, but cannot show web pages.
  Windows 10 with the runtime may work; it has not been tried.

A NEWER OR AN OLDER COPY
  Auren does not update itself and does not look for new versions. The runtime that draws pages is updated by Windows.
  Newer:  close Auren, copy your data folder somewhere safe, then unzip the new one or run its install.ps1.
  Older:  close Auren, start the older copy again. Keep the old folder or zip until you are content with the new one.
          If something of your data is missing then, put the copy of the data folder back.
          In a test, 0.2 opened a profile that 1.0 had used, and nothing was missing.

YOUR DATA
  Kept in %LOCALAPPDATA%\Auren Dev, apart from other browsers. Delete that folder to remove it.
  To keep it elsewhere, set the environment variable AUREN_DATA to a folder before starting.

AUREN SHIELD
  Keeps many advertisements and trackers from loading, not all. Short lists of Auren's own
  come with it. EasyList, EasyPrivacy and Fanboy's Annoyances are fetched from easylist.to only
  when you turn them on, under Settings, Auren Shield.
  SHIELD.txt says what it can and cannot block.

KNOWN LIMITS
  No extensions, no password manager and no updates of its own: get a new copy by hand.
  Touch, pen, screen readers, several displays and calls with a camera have not been tested.

LICENCES
  Auren is under the Mozilla Public License 2.0: LICENSE.txt. The source of this copy is commit {commit} of
    https://github.com/ayzeeyan/auren-browser
  What others wrote: THIRD-PARTY-LICENSES.txt, which also says where the source of the MPL parts is. The WebView2 Runtime is
  Microsoft's and is not included.
