use super::Model;
use crate::replay_fields::{nonnegative, nonnegative_fixed, state_fields};

state_fields!(
    Model {
        state: [
            cpu_ms,
            read_cpu_ms,
            write_cpu_ms,
            median_ms,
            sigma,
            cs2,
            hit,
            vcpu,
            ram_mb,
            base_ram_mb,
            ram_per_request_kb,
            disk_iops,
            disk_mb_s,
            disk_read_mb,
            disk_write_mb,
            hottest_key_share,
            iops,
            read_iops,
            write_iops,
            pool,
            buffer,
            fanout
        ],
        fixed: [kind]
    },
    |this, input| {
        for values in [
            &this.cpu_ms,
            &this.read_cpu_ms,
            &this.write_cpu_ms,
            &this.median_ms,
        ] {
            nonnegative_fixed(input, values.len())?;
        }
        nonnegative(input)?; // sigma
        nonnegative(input)?; // cs2
        nonnegative_fixed(input, this.hit.len())?;
        for _ in 0..6 {
            nonnegative(input)?;
        }
        for values in [
            &this.disk_read_mb,
            &this.disk_write_mb,
            &this.hottest_key_share,
            &this.iops,
        ] {
            nonnegative_fixed(input, values.len())?;
        }
        for _ in 0..5 {
            nonnegative(input)?;
        }
        Ok(())
    }
);
