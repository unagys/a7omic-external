pub(crate) fn third_person_allowed(role_is_killer: bool, enabled: bool) -> bool {

    role_is_killer && enabled

}
