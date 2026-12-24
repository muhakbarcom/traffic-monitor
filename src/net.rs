//! Bytes sent and received, read from the counters Windows keeps for each network adapter.
use std::collections::HashMap;
use windows::{core::Result, Win32::NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp}};

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Traffic { pub up: u64, pub down: u64 }

#[derive(Clone, Debug)]
pub struct Adapter {
    luid: u64,
    /// Stays the same across restarts.
    pub id: String,
    pub name: String,
    pub connected: bool,
    physical: bool,
    total: Traffic,
}

pub fn adapters() -> Result<Vec<Adapter>> {
    const HARDWARE: u8 = 1;
    const FILTER: u8 = 2;
    unsafe {
        let mut table = std::ptr::null_mut();
        GetIfTable2(&mut table).ok()?;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let found = rows.iter().filter_map(|r| {
            let flags = r.InterfaceAndOperStatusFlags._bitfield;
            // Filters repeat the traffic of the adapter they sit on.
            if flags & FILTER != 0 || r.Type == IF_TYPE_SOFTWARE_LOOPBACK { return None; }
            let name = r.Alias.split(|&c| c == 0).next().unwrap_or_default();
            Some(Adapter {
                luid: r.InterfaceLuid.Value,
                id: format!("{:032x}", r.InterfaceGuid.to_u128()),
                name: String::from_utf16_lossy(name),
                connected: r.OperStatus == IfOperStatusUp,
                physical: flags & HARDWARE != 0,
                total: Traffic { up: r.OutOctets, down: r.InOctets },
            })
        }).collect();
        FreeMibTable(table.cast());
        Ok(found)
    }
}

impl Adapter {
    /// Windows has many virtual adapters that never carry anything.
    pub fn in_use(&self) -> bool { self.connected && (self.physical || self.total != Traffic::default()) }
}

#[derive(Default)]
pub struct Meter { last: HashMap<u64, Traffic> }

impl Meter {
    /// Traffic since the previous call, for the adapter with this id or for all physical ones. Traffic through a VPN or
    /// a virtual machine also passes a physical adapter, so adding the virtual ones would count it twice.
    pub fn since_last(&mut self, now: &[Adapter], only: Option<&str>) -> Traffic {
        let mut sum = Traffic::default();
        for a in now.iter().filter(|a| only.map_or(a.physical, |id| a.id == id)) {
            // An adapter seen for the first time has nothing to compare with yet. Counters restart when it is reset.
            let Some(last) = self.last.get(&a.luid) else { continue };
            if a.total.up < last.up || a.total.down < last.down { continue; }
            sum.up += a.total.up - last.up;
            sum.down += a.total.down - last.down;
        }
        self.last = now.iter().map(|a| (a.luid, a.total)).collect();
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(luid: u64, physical: bool, up: u64, down: u64) -> Adapter {
        Adapter { luid, id: luid.to_string(), name: String::new(), connected: true, physical, total: Traffic { up, down } }
    }

    #[test]
    fn counts_only_physical_adapters_by_default() {
        let mut m = Meter::default();
        assert_eq!(m.since_last(&[adapter(1, true, 100, 100), adapter(2, false, 0, 0)], None), Traffic::default());
        assert_eq!(m.since_last(&[adapter(1, true, 110, 150), adapter(2, false, 9, 9)], None), Traffic { up: 10, down: 50 });
    }

    #[test]
    fn switching_adapter_does_not_jump() {
        let mut m = Meter::default();
        m.since_last(&[adapter(1, true, 0, 0), adapter(2, false, 5000, 5000)], None);
        assert_eq!(m.since_last(&[adapter(1, true, 7, 7), adapter(2, false, 5001, 5002)], Some("2")), Traffic { up: 1, down: 2 });
    }

    #[test]
    fn ignores_reset_and_new_adapters() {
        let mut m = Meter::default();
        m.since_last(&[adapter(1, true, 900, 900)], None);
        assert_eq!(m.since_last(&[adapter(1, true, 5, 5), adapter(3, true, 800, 800)], None), Traffic::default());
        assert_eq!(m.since_last(&[adapter(1, true, 6, 5), adapter(3, true, 800, 801)], None), Traffic { up: 1, down: 1 });
    }

    #[test]
    fn reads_the_adapters_of_this_pc() {
        for a in adapters().unwrap() { println!("{:<45} connected={} physical={} {:?}", a.name, a.connected, a.physical, a.total); }
    }
}
