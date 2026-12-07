//! SigmaOS storage-manager — block devices, partitions, filesystems, mounts.

#![forbid(unsafe_code)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

/// Errors that can occur in storage operations.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("Device not found: {0}")]
    DeviceNotFound(String),
    #[error("Partition not found: {0}")]
    PartitionNotFound(String),
    #[error("Mount point not found: {0}")]
    MountNotFound(String),
    #[error("Invalid device: {0}")]
    InvalidDevice(String),
}

/// Block device type.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum DeviceType {
    /// SATA/SAS/NVMe disk.
    Disk,
    /// Partition on a disk.
    Partition,
    /// Removable media (USB, SD card).
    Removable,
    /// Loop device.
    Loop,
    /// RAM disk.
    Ram,
    /// Optical drive.
    Optical,
}

/// Filesystem types supported by the manager.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Filesystem {
    Ext4,
    Ext3,
    Ext2,
    Xfs,
    Btrfs,
    Zfs,
    F2fs,
    Ntfs,
    Vfat,
    Exfat,
    Swap,
    Other(String),
}

impl Filesystem {
    /// Returns the filesystem name.
    pub fn as_str(&self) -> &str {
        match self {
            Filesystem::Ext4 => "ext4",
            Filesystem::Ext3 => "ext3",
            Filesystem::Ext2 => "ext2",
            Filesystem::Xfs => "xfs",
            Filesystem::Btrfs => "btrfs",
            Filesystem::Zfs => "zfs",
            Filesystem::F2fs => "f2fs",
            Filesystem::Ntfs => "ntfs",
            Filesystem::Vfat => "vfat",
            Filesystem::Exfat => "exfat",
            Filesystem::Swap => "swap",
            Filesystem::Other(s) => s.as_str(),
        }
    }
}

/// SMART health status.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum SmartStatus {
    /// Drive is healthy.
    Ok,
    /// Drive is failing or has errors.
    Failing,
    /// SMART data unavailable.
    Unknown,
}

/// A block device (disk or partition).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockDevice {
    /// Device path, e.g. `/dev/sda` or `/dev/nvme0n1p1`.
    pub path: String,
    /// Human-readable model name.
    pub model: Option<String>,
    /// Device type.
    pub device_type: DeviceType,
    /// Size in bytes.
    pub size_bytes: u64,
    /// Serial number (if known).
    pub serial: Option<String>,
    /// Whether the device is rotational (HDD vs SSD).
    pub rotational: bool,
    /// Transport bus (sata, nvme, usb, ...).
    pub bus: Option<String>,
    /// SMART health status.
    pub smart_status: SmartStatus,
    /// SMART attributes summary.
    pub smart_attributes: HashMap<String, String>,
    /// When the device was first seen.
    pub first_seen: DateTime<Utc>,
    /// When the device was last seen.
    pub last_seen: DateTime<Utc>,
}

/// A partition on a block device.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Partition {
    /// Partition path.
    pub path: String,
    /// Parent device path.
    pub parent: String,
    /// Partition number.
    pub number: u32,
    /// Size in bytes.
    pub size_bytes: u64,
    /// Partition type (MBR/GPT type string or UUID).
    pub ptype: Option<String>,
    /// Filesystem on the partition.
    pub filesystem: Option<Filesystem>,
    /// UUID of the filesystem.
    pub uuid: Option<String>,
    /// Partition label.
    pub label: Option<String>,
    /// Whether the partition is bootable.
    pub bootable: bool,
    /// Mount point if mounted.
    pub mount_point: Option<String>,
}

/// A mount entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MountEntry {
    /// Mount point path.
    pub mount_point: String,
    /// Device mounted there.
    pub device: String,
    /// Filesystem type.
    pub filesystem: Filesystem,
    /// Mount options.
    pub options: Vec<String>,
    /// Whether the mount is read-only.
    pub read_only: bool,
    /// Total size in bytes.
    pub size_bytes: u64,
    /// Used bytes.
    pub used_bytes: u64,
    /// When the mount was recorded.
    pub mounted_at: DateTime<Utc>,
}

impl MountEntry {
    /// Returns usage percentage (0-100).
    pub fn usage_percent(&self) -> f64 {
        if self.size_bytes == 0 {
            return 0.0;
        }
        (self.used_bytes as f64 / self.size_bytes as f64) * 100.0
    }
}

/// Storage manager state.
pub struct StorageManager {
    /// Block devices keyed by path.
    pub devices: HashMap<String, BlockDevice>,
    /// Partitions keyed by path.
    pub partitions: HashMap<String, Partition>,
    /// Active mounts keyed by mount point.
    pub mounts: HashMap<String, MountEntry>,
    /// Whether TRIM/discard is enabled.
    pub trim_enabled: bool,
    /// State file path.
    pub state_path: PathBuf,
}

impl StorageManager {
    /// Creates a new manager, loading state if present.
    pub fn new(state_path: PathBuf) -> Result<Self, StorageError> {
        let mut devices = HashMap::new();
        let mut partitions = HashMap::new();
        let mut mounts = HashMap::new();
        let mut trim_enabled = false;

        if state_path.exists() {
            #[derive(Deserialize)]
            struct Persist {
                devices: Vec<BlockDevice>,
                partitions: Vec<Partition>,
                mounts: Vec<MountEntry>,
                trim_enabled: bool,
            }
            let content = fs::read_to_string(&state_path)?;
            if let Ok(p) = serde_json::from_str::<Persist>(&content) {
                for d in p.devices {
                    devices.insert(d.path.clone(), d);
                }
                for pt in p.partitions {
                    partitions.insert(pt.path.clone(), pt);
                }
                for m in p.mounts {
                    mounts.insert(m.mount_point.clone(), m);
                }
                trim_enabled = p.trim_enabled;
            }
        }

        Ok(Self {
            devices,
            partitions,
            mounts,
            trim_enabled,
            state_path,
        })
    }

    /// Persists state to disk.
    pub fn save(&self) -> Result<(), StorageError> {
        #[derive(Serialize)]
        struct Persist<'a> {
            devices: Vec<&'a BlockDevice>,
            partitions: Vec<&'a Partition>,
            mounts: Vec<&'a MountEntry>,
            trim_enabled: bool,
        }
        if let Some(parent) = self.state_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let p = Persist {
            devices: self.devices.values().collect(),
            partitions: self.partitions.values().collect(),
            mounts: self.mounts.values().collect(),
            trim_enabled: self.trim_enabled,
        };
        fs::write(&self.state_path, serde_json::to_string_pretty(&p)?)?;
        Ok(())
    }

    /// Registers or updates a block device.
    pub fn add_device(&mut self, device: BlockDevice) -> Result<(), StorageError> {
        if device.path.is_empty() {
            return Err(StorageError::InvalidDevice("empty path".into()));
        }
        self.devices.insert(device.path.clone(), device);
        Ok(())
    }

    /// Removes a device.
    pub fn remove_device(&mut self, path: &str) -> bool {
        self.devices.remove(path).is_some()
    }

    /// Gets a device by path.
    pub fn get_device(&self, path: &str) -> Option<&BlockDevice> {
        self.devices.get(path)
    }

    /// Lists all devices.
    pub fn list_devices(&self) -> Vec<&BlockDevice> {
        self.devices.values().collect()
    }

    /// Lists devices with failing SMART status.
    pub fn failing_devices(&self) -> Vec<&BlockDevice> {
        self.devices
            .values()
            .filter(|d| d.smart_status == SmartStatus::Failing)
            .collect()
    }

    /// Adds a partition.
    pub fn add_partition(&mut self, partition: Partition) -> Result<(), StorageError> {
        self.partitions.insert(partition.path.clone(), partition);
        Ok(())
    }

    /// Removes a partition.
    pub fn remove_partition(&mut self, path: &str) -> bool {
        self.partitions.remove(path).is_some()
    }

    /// Lists partitions, optionally filtered by parent device.
    pub fn list_partitions(&self, parent: Option<&str>) -> Vec<&Partition> {
        self.partitions
            .values()
            .filter(|p| parent.map_or(true, |par| p.parent == par))
            .collect()
    }

    /// Records a mount.
    pub fn add_mount(&mut self, mount: MountEntry) -> Result<(), StorageError> {
        self.mounts.insert(mount.mount_point.clone(), mount);
        Ok(())
    }

    /// Removes a mount.
    pub fn remove_mount(&mut self, mount_point: &str) -> bool {
        self.mounts.remove(mount_point).is_some()
    }

    /// Lists all mounts.
    pub fn list_mounts(&self) -> Vec<&MountEntry> {
        self.mounts.values().collect()
    }

    /// Finds a mount by mount point.
    pub fn get_mount(&self, mount_point: &str) -> Option<&MountEntry> {
        self.mounts.get(mount_point)
    }

    /// Mounts using more than a threshold percentage.
    pub fn mounts_above_threshold(&self, threshold: f64) -> Vec<&MountEntry> {
        self.mounts
            .values()
            .filter(|m| m.usage_percent() > threshold)
            .collect()
    }

    /// Total storage capacity across all devices.
    pub fn total_capacity_bytes(&self) -> u64 {
        self.devices.values().map(|d| d.size_bytes).sum()
    }

    /// Enables or disables TRIM.
    pub fn set_trim(&mut self, enabled: bool) {
        self.trim_enabled = enabled;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn device(path: &str) -> BlockDevice {
        BlockDevice {
            path: path.to_string(),
            model: Some("TestDisk".to_string()),
            device_type: DeviceType::Disk,
            size_bytes: 500_000_000_000,
            serial: Some("SN123".to_string()),
            rotational: false,
            bus: Some("nvme".to_string()),
            smart_status: SmartStatus::Ok,
            smart_attributes: HashMap::new(),
            first_seen: Utc::now(),
            last_seen: Utc::now(),
        }
    }

    fn partition(path: &str, parent: &str) -> Partition {
        Partition {
            path: path.to_string(),
            parent: parent.to_string(),
            number: 1,
            size_bytes: 100_000_000_000,
            ptype: Some("linux".to_string()),
            filesystem: Some(Filesystem::Ext4),
            uuid: Some("uuid-1".to_string()),
            label: Some("root".to_string()),
            bootable: true,
            mount_point: Some("/".to_string()),
        }
    }

    #[test]
    fn test_device_creation() {
        let d = device("/dev/sda");
        assert_eq!(d.path, "/dev/sda");
        assert_eq!(d.device_type, DeviceType::Disk);
        assert_eq!(d.smart_status, SmartStatus::Ok);
    }

    #[test]
    fn test_add_list_devices() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("storage.json");
        let mut mgr = StorageManager::new(path).unwrap();
        mgr.add_device(device("/dev/sda")).unwrap();
        mgr.add_device(device("/dev/nvme0n1")).unwrap();

        assert_eq!(mgr.list_devices().len(), 2);
        assert!(mgr.get_device("/dev/sda").is_some());
    }

    #[test]
    fn test_failing_devices() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("storage.json");
        let mut mgr = StorageManager::new(path).unwrap();
        let mut bad = device("/dev/sdb");
        bad.smart_status = SmartStatus::Failing;
        mgr.add_device(device("/dev/sda")).unwrap();
        mgr.add_device(bad).unwrap();

        assert_eq!(mgr.failing_devices().len(), 1);
        assert_eq!(mgr.failing_devices()[0].path, "/dev/sdb");
    }

    #[test]
    fn test_partitions() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("storage.json");
        let mut mgr = StorageManager::new(path).unwrap();
        mgr.add_device(device("/dev/sda")).unwrap();
        mgr.add_partition(partition("/dev/sda1", "/dev/sda"))
            .unwrap();
        mgr.add_partition(partition("/dev/sda2", "/dev/sda"))
            .unwrap();

        assert_eq!(mgr.list_partitions(Some("/dev/sda")).len(), 2);
        assert_eq!(mgr.list_partitions(Some("/dev/other")).len(), 0);
    }

    #[test]
    fn test_mounts() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("storage.json");
        let mut mgr = StorageManager::new(path).unwrap();
        mgr.add_mount(MountEntry {
            mount_point: "/".to_string(),
            device: "/dev/sda1".to_string(),
            filesystem: Filesystem::Ext4,
            options: vec!["rw".to_string()],
            read_only: false,
            size_bytes: 100_000_000_000,
            used_bytes: 50_000_000_000,
            mounted_at: Utc::now(),
        })
        .unwrap();

        let m = mgr.get_mount("/").unwrap();
        assert_eq!(m.usage_percent(), 50.0);
        assert_eq!(mgr.list_mounts().len(), 1);
    }

    #[test]
    fn test_mounts_above_threshold() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("storage.json");
        let mut mgr = StorageManager::new(path).unwrap();
        mgr.add_mount(MountEntry {
            mount_point: "/".to_string(),
            device: "/dev/sda1".to_string(),
            filesystem: Filesystem::Ext4,
            options: vec![],
            read_only: false,
            size_bytes: 100,
            used_bytes: 90,
            mounted_at: Utc::now(),
        })
        .unwrap();
        mgr.add_mount(MountEntry {
            mount_point: "/boot".to_string(),
            device: "/dev/sda2".to_string(),
            filesystem: Filesystem::Vfat,
            options: vec![],
            read_only: false,
            size_bytes: 100,
            used_bytes: 10,
            mounted_at: Utc::now(),
        })
        .unwrap();

        let high = mgr.mounts_above_threshold(80.0);
        assert_eq!(high.len(), 1);
        assert_eq!(high[0].mount_point, "/");
    }

    #[test]
    fn test_total_capacity() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("storage.json");
        let mut mgr = StorageManager::new(path).unwrap();
        mgr.add_device(device("/dev/sda")).unwrap();
        let mut d2 = device("/dev/sdb");
        d2.size_bytes = 250_000_000_000;
        mgr.add_device(d2).unwrap();

        assert_eq!(mgr.total_capacity_bytes(), 750_000_000_000);
    }

    #[test]
    fn test_trim_toggle() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("storage.json");
        let mut mgr = StorageManager::new(path).unwrap();
        assert!(!mgr.trim_enabled);
        mgr.set_trim(true);
        assert!(mgr.trim_enabled);
    }

    #[test]
    fn test_persistence() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("storage.json");
        let mut mgr = StorageManager::new(path.clone()).unwrap();
        mgr.add_device(device("/dev/sda")).unwrap();
        mgr.save().unwrap();

        let loaded = StorageManager::new(path).unwrap();
        assert_eq!(loaded.devices.len(), 1);
    }

    #[test]
    fn test_filesystem_names() {
        assert_eq!(Filesystem::Ext4.as_str(), "ext4");
        assert_eq!(Filesystem::Btrfs.as_str(), "btrfs");
        assert_eq!(Filesystem::Zfs.as_str(), "zfs");
        assert_eq!(Filesystem::Swap.as_str(), "swap");
    }
}
