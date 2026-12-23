# SigmaOS-storage-manager

Storage device, partition, filesystem, and mount management for SigmaOS.

## Features

- **Block Devices**: Disks, partitions, removable media, loop, RAM, optical
- **SMART Health**: Ok/Failing/Unknown status tracking with attributes
- **Partitions**: Parent device tracking, filesystem, UUID, label, bootable
- **Mounts**: Filesystem type, options, read-only, usage percentage
- **Usage Alerts**: Find mounts above a threshold
- **TRIM Support**: Enable/disable discard for SSDs
- **JSON Persistence**: `$XDG_STATE_HOME/sigmaos/storage-manager.json`

## CLI

```
sigmaos-storage-manager devices
sigmaos-storage-manager add-device <path> <type> <size_bytes>
sigmaos-storage-manager remove-device <path>
sigmaos-storage-manager smart <path> <ok|failing|unknown>
sigmaos-storage-manager partitions [parent]
sigmaos-storage-manager add-partition <path> <parent> <num> <size>
sigmaos-storage-manager mounts
sigmaos-storage-manager add-mount <mp> <dev> <fs> <size> <used>
sigmaos-storage-manager remove-mount <mp>
sigmaos-storage-manager trim <on|off>
sigmaos-storage-manager stats
sigmaos-storage-manager path
```

## What's next

- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-volume-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-volume-manager) — volume-manager backend-dispatch wrapper - disk/volume CLI
- [SigmaOS-file-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-file-manager) — File manager core - navigation, operations, previews; file registry CLI
- [SigmaOS-backup-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-backup-manager) — Backup job and restore point management

## Depends on

- [SigmaOS-system](https://github.com/AaryanSinghChauhan09/SigmaOS-system) — Base system orchestration, process supervision, and resource management
