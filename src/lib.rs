pub mod errors;
pub mod tclab;

#[cfg(test)]
mod tests {
    use crate::tclab::*;
    use std::time::Duration;

    fn lab() -> Tclab {
        Tclab::new().expect("TCLab should be plugged in")
    }

    #[test]
    #[ignore]
    fn connects_automatically() {
        lab(); // passing means find + open + VER all worked
    }

    #[test]
    #[ignore]
    fn temperatures_are_sensible() {
        let mut lab = lab();
        for t in [lab.t1().unwrap(), lab.t2().unwrap()] {
            assert!((0.0..=100.0).contains(&t), "odd temperature: {t}");
        }
    }

    #[test]
    #[ignore]
    fn setter_returns_applied_value_and_reads_back() {
        let mut lab = lab();
        assert_eq!(lab.set_heater1(30.0).unwrap(), 30.0);
        assert_eq!(lab.heater1().unwrap(), 30.0);
        lab.off().unwrap();
    }

    #[test]
    #[ignore]
    fn out_of_range_values_are_clamped() {
        let mut lab = lab();
        assert_eq!(lab.set_heater1(150.0).unwrap(), 100.0);
        assert_eq!(lab.set_heater1(-5.0).unwrap(), 0.0);
    }

    #[test]
    #[ignore]
    fn drop_turns_heaters_off() {
        {
            let mut lab = lab();
            lab.set_heater1(50.0).unwrap();
        } // lab is dropped here, so Drop should send Q1 0
        assert_eq!(lab().heater1().unwrap(), 0.0);
    }

    #[test]
    #[ignore] // 10 sec wait time for heating up
    fn heater_actually_heats() {
        let mut lab = lab();
        let t1_start = lab.t1().unwrap();
        let t2_start = lab.t2().unwrap();
        lab.set_heater1(100.0).unwrap();
        lab.set_heater2(100.0).unwrap();
        std::thread::sleep(Duration::from_secs(30));
        let t1_end = lab.t1().unwrap();
        let t2_end = lab.t2().unwrap();
        lab.off().unwrap();
        assert!((t1_end > t1_start + 1.0) && (t2_end > t2_start + 1.0), "T1 went from {t1_start} to {t1_end}\nT2 went from {t2_start} to {t2_end}\n");
    }

    #[test] // no board needed
    fn bad_port_name_gives_error() {
        let result = Tclab::builder().port("/dev/does-not-exist").open();
        assert!(result.is_err());
    }
}
