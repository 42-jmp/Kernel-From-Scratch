//! Lecture des informations transmises par GRUB (protocole Multiboot 1).
//!
//! Au démarrage, GRUB laisse dans EBX l'adresse d'une structure
//! `multiboot_info` décrivant la machine : quantité de RAM, carte mémoire,
//! ligne de commande, nom du chargeur…
//!
//! [`BootInfo::from_raw`] est le **seul** endroit qui lit cette mémoire brute.
//! Il **copie** tout ce qui est utile dans une structure Rust ordinaire : le
//! reste du kernel n'a plus jamais besoin de `unsafe`, et KFS-3 pourra
//! réutiliser la mémoire de GRUB sans casser `BootInfo`.
//!
//! Spécification : <https://www.gnu.org/software/grub/manual/multiboot/multiboot.html>

#![allow(unsafe_code)]

use core::fmt;
use core::mem::size_of;

use crate::klib::FixedStr;

/// Valeur que GRUB met dans EAX pour prouver qu'il respecte Multiboot.
pub const BOOTLOADER_MAGIC: u32 = 0x2BAD_B002;

/// Nombre maximal de zones mémoire conservées.
pub const MAX_REGIONS: usize = 32;

// Bits du champ `flags` : indiquent quels champs sont valides.
const FLAG_MEMORY: u32 = 1 << 0;
const FLAG_CMDLINE: u32 = 1 << 2;
const FLAG_MEMORY_MAP: u32 = 1 << 6;
const FLAG_BOOTLOADER_NAME: u32 = 1 << 9;

/// Structure `multiboot_info`, telle que GRUB la laisse en mémoire.
#[repr(C)]
#[derive(Clone, Copy)]
struct RawInfo {
    flags: u32,
    mem_lower: u32,
    mem_upper: u32,
    boot_device: u32,
    cmdline: u32,
    mods_count: u32,
    mods_addr: u32,
    syms: [u32; 4],
    mmap_length: u32,
    mmap_addr: u32,
    drives_length: u32,
    drives_addr: u32,
    config_table: u32,
    boot_loader_name: u32,
}

/// Une entrée de la carte mémoire. `packed` : pas d'octets de remplissage,
/// les champs 64 bits ne sont donc pas alignés (lecture avec `read_unaligned`).
#[repr(C, packed)]
#[derive(Clone, Copy)]
struct RawMemoryMapEntry {
    /// Taille de l'entrée **sans** ce champ.
    size: u32,
    base: u64,
    length: u64,
    kind: u32,
}

/// Erreur si le kernel n'a pas été démarré par un chargeur Multiboot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootError {
    /// EAX ne contenait pas [`BOOTLOADER_MAGIC`].
    BadMagic(u32),
    /// L'adresse de la structure était nulle.
    NullInfo,
}

impl fmt::Display for BootError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic(magic) => write!(f, "magic Multiboot invalide ({magic:#010x})"),
            Self::NullInfo => f.write_str("structure Multiboot absente"),
        }
    }
}

/// Type d'une zone de la carte mémoire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionKind {
    /// RAM libre, utilisable par le kernel.
    Available,
    /// Réservée (BIOS, matériel…).
    Reserved,
    /// Tables ACPI, récupérables après lecture.
    AcpiReclaimable,
    /// Mémoire ACPI à préserver.
    AcpiNvs,
    /// RAM défectueuse.
    Defective,
    /// Type inconnu.
    Unknown(u32),
}

impl RegionKind {
    fn from_raw(kind: u32) -> Self {
        match kind {
            1 => Self::Available,
            2 => Self::Reserved,
            3 => Self::AcpiReclaimable,
            4 => Self::AcpiNvs,
            5 => Self::Defective,
            other => Self::Unknown(other),
        }
    }

    /// Nom lisible du type.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Reserved => "reserved",
            Self::AcpiReclaimable => "ACPI reclaimable",
            Self::AcpiNvs => "ACPI NVS",
            Self::Defective => "defective",
            Self::Unknown(_) => "unknown",
        }
    }
}

/// Une zone de la mémoire physique.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryRegion {
    /// Adresse physique de début.
    pub base: u64,
    /// Taille en octets.
    pub length: u64,
    /// Type de zone.
    pub kind: RegionKind,
}

impl MemoryRegion {
    const EMPTY: Self = Self { base: 0, length: 0, kind: RegionKind::Reserved };

    /// Adresse juste après la zone.
    pub const fn end(&self) -> u64 {
        self.base + self.length
    }
}

/// Mémoire « basique » donnée par le BIOS, en Kio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BasicMemory {
    /// RAM sous 1 Mio (en général 639 Kio).
    pub lower_kib: u32,
    /// RAM contiguë au-dessus de 1 Mio.
    pub upper_kib: u32,
}

/// Informations de démarrage, copiées depuis la structure de GRUB.
#[derive(Debug, Clone)]
pub struct BootInfo {
    bootloader: FixedStr<64>,
    cmdline: FixedStr<128>,
    memory: Option<BasicMemory>,
    regions: [MemoryRegion; MAX_REGIONS],
    region_count: usize,
}

impl BootInfo {
    /// Lit et copie la structure Multiboot.
    ///
    /// # Safety
    /// `magic` et `info_addr` doivent être les valeurs exactes de EAX et EBX
    /// au moment où GRUB a appelé `_start`, et la mémoire de GRUB ne doit pas
    /// encore avoir été réutilisée.
    pub unsafe fn from_raw(magic: u32, info_addr: u32) -> Result<Self, BootError> {
        if magic != BOOTLOADER_MAGIC {
            return Err(BootError::BadMagic(magic));
        }
        if info_addr == 0 {
            return Err(BootError::NullInfo);
        }

        // SAFETY: le magic est correct, donc GRUB garantit qu'une structure
        // `multiboot_info` valide se trouve à cette adresse.
        let raw = unsafe { (info_addr as *const RawInfo).read_unaligned() };

        let mut info = Self {
            bootloader: FixedStr::new(),
            cmdline: FixedStr::new(),
            memory: None,
            regions: [MemoryRegion::EMPTY; MAX_REGIONS],
            region_count: 0,
        };

        if raw.flags & FLAG_MEMORY != 0 {
            info.memory = Some(BasicMemory { lower_kib: raw.mem_lower, upper_kib: raw.mem_upper });
        }
        if raw.flags & FLAG_CMDLINE != 0 {
            // SAFETY: flag présent => `cmdline` pointe vers une chaîne C.
            info.cmdline = unsafe { read_c_string(raw.cmdline) };
        }
        if raw.flags & FLAG_BOOTLOADER_NAME != 0 {
            // SAFETY: flag présent => `boot_loader_name` pointe vers une chaîne C.
            info.bootloader = unsafe { read_c_string(raw.boot_loader_name) };
        }
        if raw.flags & FLAG_MEMORY_MAP != 0 {
            // SAFETY: flag présent => la carte mémoire est valide.
            unsafe { info.read_memory_map(raw.mmap_addr, raw.mmap_length) };
        }
        Ok(info)
    }

    /// Copie les entrées de la carte mémoire.
    ///
    /// # Safety
    /// `[addr, addr + length)` doit contenir une carte mémoire Multiboot valide.
    unsafe fn read_memory_map(&mut self, addr: u32, length: u32) {
        let mut current = addr as usize;
        let end = current + length as usize;

        while current + size_of::<RawMemoryMapEntry>() <= end && self.region_count < MAX_REGIONS {
            // SAFETY: l'entrée est entièrement dans la zone garantie par l'appelant.
            let entry = unsafe { (current as *const RawMemoryMapEntry).read_unaligned() };
            self.regions[self.region_count] = MemoryRegion {
                base: entry.base,
                length: entry.length,
                kind: RegionKind::from_raw(entry.kind),
            };
            self.region_count += 1;
            // `size` ne compte pas son propre champ (4 octets).
            current += entry.size as usize + size_of::<u32>();
        }
    }

    /// Nom du chargeur d'amorçage (ex. « GRUB 2.12 »), s'il est connu.
    pub fn bootloader(&self) -> Option<&str> {
        Some(self.bootloader.as_str()).filter(|name| !name.is_empty())
    }

    /// Ligne de commande complète (ex. `debug=1 mode=test`).
    pub fn cmdline(&self) -> &str {
        self.cmdline.as_str()
    }

    /// Valeur d'un argument `clé=valeur` de la ligne de commande.
    ///
    /// Avec la ligne `debug=1 mode=test`, `cmdline_arg("mode")` renvoie
    /// `Some("test")`. Permet de configurer le kernel depuis `iso/grub.cfg`.
    pub fn cmdline_arg(&self, key: &str) -> Option<&str> {
        parse_cmdline_arg(self.cmdline(), key)
    }

    /// Mémoire basse/haute donnée par le BIOS.
    pub fn basic_memory(&self) -> Option<BasicMemory> {
        self.memory
    }

    /// Carte mémoire détaillée (vide si GRUB ne l'a pas fournie).
    pub fn memory_map(&self) -> &[MemoryRegion] {
        &self.regions[..self.region_count]
    }

    /// Total de RAM utilisable d'après la carte mémoire, en octets.
    pub fn available_memory(&self) -> u64 {
        self.memory_map()
            .iter()
            .filter(|region| region.kind == RegionKind::Available)
            .map(|region| region.length)
            .sum()
    }
}

/// Cherche `key=valeur` parmi les mots de `cmdline`.
fn parse_cmdline_arg<'a>(cmdline: &'a str, key: &str) -> Option<&'a str> {
    cmdline.split_ascii_whitespace().find_map(|word| {
        let (name, value) = word.split_once('=')?;
        (name == key).then_some(value)
    })
}

/// Copie une chaîne C (terminée par un octet nul) dans un [`FixedStr`].
///
/// # Safety
/// `addr` doit pointer vers une chaîne terminée par un octet nul, ou au moins
/// `N` octets lisibles.
unsafe fn read_c_string<const N: usize>(addr: u32) -> FixedStr<N> {
    let mut bytes = [0u8; N];
    let mut len = 0;
    let ptr = addr as *const u8;
    while len < N {
        // SAFETY: on s'arrête au premier octet nul (garanti par l'appelant).
        let byte = unsafe { ptr.add(len).read() };
        if byte == 0 {
            break;
        }
        bytes[len] = byte;
        len += 1;
    }
    FixedStr::from_ascii_lossy(&bytes[..len])
}

#[cfg(kernel_test)]
pub(crate) mod tests {
    use super::*;

    pub const TESTS: &[crate::testing::Test] = crate::test_list![cmdline_args];

    fn cmdline_args() {
        let line = "/boot/kfs.bin mode=test  debug=1";
        assert_eq!(parse_cmdline_arg(line, "mode"), Some("test"));
        assert_eq!(parse_cmdline_arg(line, "debug"), Some("1"));
        assert_eq!(parse_cmdline_arg(line, "mod"), None);
        assert_eq!(parse_cmdline_arg("", "mode"), None);
    }
}
