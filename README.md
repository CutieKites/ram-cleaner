# RAM Cleaner (Rust)

Ultra-lightweight Windows 5-in-1 RAM cleaner written in **zero-dependency Rust** (`std` + direct Win32/NT/GDI+ FFI).

Replicates all 5 actions from Sysinternals RAMMap's **Empty** menu in one click or command:
1. Empty Working Sets (`NtSetSystemInformation(SystemMemoryListInformation, MemoryEmptyWorkingSets)`)
2. Empty System Working Set (`SetSystemFileCacheSize(-1, -1, 0)`)
3. Empty Modified Page List (`MemoryFlushModifiedList`)
4. Empty Standby List (`MemoryPurgeStandbyList`)
5. Empty Priority 0 Standby List (`MemoryPurgeLowPriorityStandbyList`)

## Two Versions

### 1. Floaty Widget (`ram_cleaner_widget.exe`, ~163 KB)
- Always-on-top (`WS_EX_TOPMOST`), draggable, rounded dark widget (`236 × 108` px).
- Anti-aliased circular RAM % meter + `used / total GB` readout.
- **One-click `Clean 5x`** button + **Auto-Clean** toggle (default `80%`, 60s cooldown).
- Right-click or click **`⋯`** to adjust threshold (`70%`–`90%` / `Off`), run any single section, or hide to the system tray.

### 2. Terminal CLI (`ram_cleaner_cli.exe`, ~147 KB)
```powershell
ram_cleaner_cli.exe              # Empty all 5 sections once
ram_cleaner_cli.exe --status     # Show current RAM usage
ram_cleaner_cli.exe --watch 80   # Auto-clean in terminal when RAM >= 80%
ram_cleaner_cli.exe --1 .. --5   # Run a single section
```

## Build
```powershell
cargo build --release
```
Both executables embed a `requireAdministrator` UAC manifest via `build.rs`.
