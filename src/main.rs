use sigmaos_storage_manager::{
    BlockDevice, DeviceType, Filesystem, MountEntry, Partition, SmartStatus, StorageManager,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process;

fn state_path() -> PathBuf {
    dirs::state_dir()
        .map(|p| p.join("sigmaos/storage-manager.json"))
        .unwrap_or_else(|| PathBuf::from("/var/lib/sigmaos/storage-manager.json"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <command> [args]", args[0]);
        eprintln!("Commands:");
        eprintln!("  devices                 List block devices");
        eprintln!("  add-device <path> <type> <size_bytes>  Add device");
        eprintln!("  remove-device <path>    Remove device");
        eprintln!("  smart <path> <ok|failing|unknown>  Set SMART status");
        eprintln!("  partitions [parent]     List partitions");
        eprintln!("  add-partition <path> <parent> <num> <size>  Add partition");
        eprintln!("  mounts                  List mounts");
        eprintln!("  add-mount <mp> <dev> <fs> <size> <used>  Add mount");
        eprintln!("  remove-mount <mp>       Remove mount");
        eprintln!("  trim <on|off>           Toggle TRIM");
        eprintln!("  stats                   Show statistics");
        eprintln!("  path                    Show state path");
        process::exit(1);
    }

    let mut mgr = StorageManager::new(state_path())?;

    match args[1].as_str() {
        "devices" => {
            for d in mgr.list_devices() {
                println!(
                    "{} type={:?} size={} smart={:?} rotational={} bus={:?}",
                    d.path, d.device_type, d.size_bytes, d.smart_status, d.rotational, d.bus
                );
            }
        }
        "add-device" => {
            if args.len() < 5 {
                eprintln!("Usage: {} add-device <path> <type> <size_bytes>", args[0]);
                process::exit(1);
            }
            let dtype = match args[3].as_str() {
                "partition" => DeviceType::Partition,
                "removable" => DeviceType::Removable,
                "loop" => DeviceType::Loop,
                "ram" => DeviceType::Ram,
                "optical" => DeviceType::Optical,
                _ => DeviceType::Disk,
            };
            let dev = BlockDevice {
                path: args[2].clone(),
                model: None,
                device_type: dtype,
                size_bytes: args[4].parse()?,
                serial: None,
                rotational: false,
                bus: None,
                smart_status: SmartStatus::Unknown,
                smart_attributes: HashMap::new(),
                first_seen: chrono::Utc::now(),
                last_seen: chrono::Utc::now(),
            };
            mgr.add_device(dev)?;
            mgr.save()?;
            println!("Device added");
        }
        "remove-device" => {
            if args.len() < 3 {
                eprintln!("Usage: {} remove-device <path>", args[0]);
                process::exit(1);
            }
            if mgr.remove_device(&args[2]) {
                mgr.save()?;
                println!("Device removed");
            } else {
                eprintln!("Device not found");
                process::exit(1);
            }
        }
        "smart" => {
            if args.len() < 4 {
                eprintln!("Usage: {} smart <path> <ok|failing|unknown>", args[0]);
                process::exit(1);
            }
            if let Some(d) = mgr.devices.get_mut(&args[2]) {
                d.smart_status = match args[3].as_str() {
                    "ok" => SmartStatus::Ok,
                    "failing" => SmartStatus::Failing,
                    _ => SmartStatus::Unknown,
                };
                mgr.save()?;
                println!("SMART status updated");
            } else {
                eprintln!("Device not found");
                process::exit(1);
            }
        }
        "partitions" => {
            let parent = args.get(2).map(|s| s.as_str());
            for p in mgr.list_partitions(parent) {
                println!(
                    "{} parent={} num={} size={} fs={:?} mp={:?}",
                    p.path, p.parent, p.number, p.size_bytes, p.filesystem, p.mount_point
                );
            }
        }
        "add-partition" => {
            if args.len() < 6 {
                eprintln!(
                    "Usage: {} add-partition <path> <parent> <num> <size>",
                    args[0]
                );
                process::exit(1);
            }
            let part = Partition {
                path: args[2].clone(),
                parent: args[3].clone(),
                number: args[4].parse()?,
                size_bytes: args[5].parse()?,
                ptype: None,
                filesystem: None,
                uuid: None,
                label: None,
                bootable: false,
                mount_point: None,
            };
            mgr.add_partition(part)?;
            mgr.save()?;
            println!("Partition added");
        }
        "mounts" => {
            for m in mgr.list_mounts() {
                println!(
                    "{} dev={} fs={} ro={} usage={:.1}%",
                    m.mount_point,
                    m.device,
                    m.filesystem.as_str(),
                    m.read_only,
                    m.usage_percent()
                );
            }
        }
        "add-mount" => {
            if args.len() < 7 {
                eprintln!("Usage: {} add-mount <mp> <dev> <fs> <size> <used>", args[0]);
                process::exit(1);
            }
            let fs_type = match args[4].as_str() {
                "ext4" => Filesystem::Ext4,
                "xfs" => Filesystem::Xfs,
                "btrfs" => Filesystem::Btrfs,
                "zfs" => Filesystem::Zfs,
                "ntfs" => Filesystem::Ntfs,
                "vfat" => Filesystem::Vfat,
                "swap" => Filesystem::Swap,
                _ => Filesystem::Other(args[4].clone()),
            };
            let mount = MountEntry {
                mount_point: args[2].clone(),
                device: args[3].clone(),
                filesystem: fs_type,
                options: Vec::new(),
                read_only: false,
                size_bytes: args[5].parse()?,
                used_bytes: args[6].parse()?,
                mounted_at: chrono::Utc::now(),
            };
            mgr.add_mount(mount)?;
            mgr.save()?;
            println!("Mount added");
        }
        "remove-mount" => {
            if args.len() < 3 {
                eprintln!("Usage: {} remove-mount <mp>", args[0]);
                process::exit(1);
            }
            if mgr.remove_mount(&args[2]) {
                mgr.save()?;
                println!("Mount removed");
            } else {
                eprintln!("Mount not found");
                process::exit(1);
            }
        }
        "trim" => {
            if args.len() < 3 {
                eprintln!("Usage: {} trim <on|off>", args[0]);
                process::exit(1);
            }
            mgr.set_trim(args[2] == "on");
            mgr.save()?;
            println!(
                "TRIM {}",
                if args[2] == "on" {
                    "enabled"
                } else {
                    "disabled"
                }
            );
        }
        "stats" => {
            println!("Storage Statistics:");
            println!("  Devices: {}", mgr.devices.len());
            println!("  Failing devices: {}", mgr.failing_devices().len());
            println!("  Partitions: {}", mgr.partitions.len());
            println!("  Mounts: {}", mgr.mounts.len());
            println!("  Total capacity: {} bytes", mgr.total_capacity_bytes());
            println!("  TRIM: {}", mgr.trim_enabled);
        }
        "path" => println!("{}", state_path().display()),
        _ => {
            eprintln!("Unknown command: {}", args[1]);
            process::exit(1);
        }
    }
    Ok(())
}
