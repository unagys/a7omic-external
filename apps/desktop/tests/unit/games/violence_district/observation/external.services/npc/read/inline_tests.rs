use super::scp_name;

#[test]
fn accepts_only_supported_scp_names() {

    for name in ["SCP-1", "scp2", "ScP 8", "SCP-01"] {
        assert!(scp_name(name), "{name}");
    }
    for name in ["SCP", "SCP-0", "SCP-9", "SCP-173", "SCP-1 Room"] {
        assert!(!scp_name(name), "{name}");
    }

}
