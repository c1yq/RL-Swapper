# Changelog

## 5.6.4

Coming from v5.4.5? You can now review a shared pack one change at a time, keep your own controls and graphics, and search the catalog using names from your installed game. This update also improves small windows, backup checks and recovery after interrupted work.

- **Graphics and Controls** keep the apply, import and restore buttons readable in compact windows. Hover over a shortened preset name or graphics label for details.
- **Audio and Replays** fit their lists around the controls above and below them. Empty folders and unsuccessful searches have separate messages. Refresh keeps a draft replay name if the same match is still on disk and unchanged.
- **Search and scrolling** keep the search field steady as you type. Click the clear button to type another query immediately. Long lists now use the same row spacing when you scroll as when they first appear.
- **Cosmetics** distinguishes items with the same name by quality, or by product ID when the quality also matches. Both pickers keep the original catalog IDs.
- **Backups and Reset** include shared Workshop files, even when they are the only tracked changes. A full reset removes only verified Workshop copies. Incomplete scans no longer report that all game files are original.
- **Confirmations** expire when you leave a tab or press Escape. Settings recovery messages keep the next step visible. Hover over the message to see the file path or error.

## 5.6.3

- **Workshop** now checks new imports against the files originally saved. If you edit a map outside the app, import the edited version separately. Older library entries remain readable but lack the original file fingerprints. Use **Refresh** to reload both the local library and online listings.
- **Clean Apply** checks the map and its bundled textures before resetting your loadout. If a texture name is already in use with different contents, Swapper reports the conflicting file. Underpass also checks that the game is closed when you double-click a map.
- **Export Replay** verifies the selected match and the finished copy before replacing an older export. Choose a different filename or folder from the original. You can continue browsing while the copy runs.
- **Settings recovery** repairs a damaged fallback copy on the next successful save and keeps the unreadable data for inspection. **Install & Restart** waits for unsaved Game Text and settings problems to be resolved.
- **Background tasks** now recover individually after a failure. A delayed audio preview or icon from your previous game folder cannot replace the current selection.

## 5.6.2

- **Backups** checks the vault and the installation’s backup records, including swaps with a missing local `.bak`. Restore All checks its sources before the first restore. Incomplete scans and cache cleanup errors stay visible.
- **Workshop** reads the new Modify listings and download links. Importing another version of a map keeps the original and adds a numbered copy. Importing the same files again reuses the existing copy. Maps used by another installation stay protected.
- **Replays** saves a verified copy under `Backups\Replays\Removed` before removal. Use **Undo removal** for the most recent replay during this session or **Backups** to find older copies.
- **Controls and Graphics** keep a verification record beside new `.swapper-bak` files. Keep the matching `.swapper-bak.json` with each backup. Preset capture checks the active settings before saving or reapplying.
- **Game Text** warns about unsaved edits and refuses to apply a preset when its phrases no longer match. Standalone decal swaps now use the target package name. Arena swaps exclude unchanged donor files from the result.
- **App settings** recover from `Config\state.previous.json` if the primary file is damaged. Opening Swapper twice brings the existing window forward. The folder picker accepts the installation root, `TAGame` or `CookedPCConsole`.

## 5.6.1

- Saving over a preset now asks for confirmation. Failed saves roll back file replacements. Deleting a preset leaves unrelated files and folders in place.
- Save and **Re-Apply All** stop if an active image, audio source or settings file is missing. Restore the missing file or remove the affected change before retrying.
- If an imported pack changes during review, reopen it to review the new contents. Failed imports release their reserved folder so you can reuse the name.
- Undo refreshes the affected editors and keeps unrelated Studio drafts. It checks linked arena lighting before restoring a sky. A failed Workshop reset keeps the map textures for retry.
