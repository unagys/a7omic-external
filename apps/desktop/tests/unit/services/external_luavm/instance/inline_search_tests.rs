use super::*;

fn named_graph(graph: &[(usize, Vec<usize>)], names: &[usize], classes: &[usize]) -> Arc<GraphProcess> {

    let process = GraphProcess::new(graph);
    let mut nodes = HashSet::from([1]);
    for (id, children) in graph {

        nodes.insert(*id);
        nodes.extend(children);

    }
    let mut memory = process.memory.lock();
    for id in nodes {

        let container = 0x2_0000_0000 + id * 0x1_000;
        let name = container + offsets::instance::name();
        let descriptor = container + 0x200;
        let class_name = container + 0x400;
        let label = if names.contains(&id) { "wanted01" } else { "other001" };
        let class = if classes.contains(&id) { "MeshPart" } else { "Instance" };

        memory.insert(address(id) + offsets::instance::name_container(), container);
        memory.insert(name + offsets::misc::string_length(), 8);
        memory.insert(name, usize::from_le_bytes(label.as_bytes().try_into().unwrap()));
        memory.insert(address(id) + offsets::instance::class_descriptor(), descriptor);
        memory.insert(descriptor + offsets::instance::class_name(), class_name);
        memory.insert(class_name + offsets::misc::string_length(), 8);
        memory.insert(class_name, usize::from_le_bytes(class.as_bytes().try_into().unwrap()));

    }
    drop(memory);

    process

}

#[test]
fn a_first_child_match_does_not_read_its_children_or_materialize_the_full_result() {

    let process = named_graph(&[(1, vec![2, 3]), (2, (4..1_028).collect()), (3, (1_028..2_052).collect())], &[2], &[]);
    let source = format!(
        "local found = workspace:FindFirstChild('wanted01', true)
         assert(found and found.Address == {})
         print('first')",
        address(2),
    );
    let (outcome, lines) = run(&process, &source);

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(lines, ["first"]);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 1);

}

#[test]
fn name_search_preserves_breadth_first_order_duplicates_cycles_and_root_exclusion() {

    let process = named_graph(&[(1, vec![2, 2, 3, 1]), (2, vec![1, 4, 4]), (3, vec![4])], &[3, 4], &[]);
    let source = format!(
        "local found = workspace:FindFirstChild('wanted01', true)
         assert(found and found.Address == {})",
        address(3),
    );
    let (outcome, _) = run(&process, &source);

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 2);

    let process = named_graph(&[(1, vec![2, 2, 3, 1]), (2, vec![1, 4, 4]), (3, vec![4])], &[1, 4], &[]);
    let source = format!(
        "local found = workspace:FindFirstChild('wanted01', true)
         assert(found and found.Address == {})",
        address(4),
    );
    let (outcome, _) = run(&process, &source);

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 3);

}

#[test]
fn class_search_keeps_the_first_breadth_first_inherited_class_match() {

    let process = named_graph(&[(1, vec![2, 3]), (2, vec![4])], &[], &[1, 3, 4]);
    let source = format!(
        "local found = workspace:FindFirstChildWhichIsA('BasePart', true)
         assert(found and found.Address == {})
         assert(found.ClassName == 'MeshPart')",
        address(3),
    );
    let (outcome, _) = run(&process, &source);

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 2);

}

#[test]
fn search_checks_the_last_depth_without_reading_or_matching_beyond_it() {

    let last = usize::from(__descendant_depth) + 1;
    let graph = (1..=last + 1).map(|id| (id, vec![id + 1])).collect::<Vec<_>>();
    let process = named_graph(&graph, &[last], &[]);
    let source = format!(
        "local found = workspace:FindFirstChild('wanted01', true)
         assert(found and found.Address == {})",
        address(last),
    );
    let (outcome, _) = run(&process, &source);

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(process.child_reads.load(Ordering::Acquire), usize::from(__descendant_depth));

    let process = named_graph(&graph, &[last + 1], &[]);
    let (outcome, _) = run(&process, "assert(workspace:FindFirstChild('wanted01', true) == nil)");

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(process.child_reads.load(Ordering::Acquire), usize::from(__descendant_depth));

}

#[test]
fn search_keeps_the_admitted_prefix_limit_and_matches_its_last_node() {

    let last = __descendant_limit + 1;
    let graph = [(1, (2..=last + 1).collect())];
    let process = named_graph(&graph, &[last], &[]);
    let source = format!(
        "local found = workspace:FindFirstChild('wanted01', true)
         assert(found and found.Address == {})",
        address(last),
    );
    let (outcome, _) = run(&process, &source);

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 1);

    let process = named_graph(&graph, &[last + 1], &[]);
    let (outcome, _) = run(&process, "assert(workspace:FindFirstChild('wanted01', true) == nil)");

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 1);

}

#[test]
fn unrelated_later_child_errors_do_not_reject_a_completed_match_but_descendants_still_fail() {

    let process = named_graph(&[(1, vec![2, 3])], &[2], &[]);
    process.memory.lock().remove(&(address(3) + offsets::instance::children_start()));
    let (outcome, _) = run(&process, "assert(workspace:FindFirstChild('wanted01', true) ~= nil)");

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 1);
    process.child_reads.store(0, Ordering::Release);
    let (outcome, _) = run(&process, "workspace:GetDescendants()");

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Failed);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 3);

}

#[test]
fn searched_prefix_errors_and_stale_targets_still_reject_lookup() {

    let process = named_graph(&[(1, vec![2, 3])], &[3], &[]);
    process.memory.lock().remove(&(address(2) + offsets::instance::name_container()));
    let (outcome, _) = run(&process, "workspace:FindFirstChild('wanted01', true)");

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Failed);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 1);

    for source in [
        "workspace:FindFirstChild('wanted01', true)",
        "workspace:FindFirstChildWhichIsA('BasePart', true)",
    ] {

        let process = named_graph(&[(1, vec![2])], &[2], &[2]);
        process.current.store(false, Ordering::Release);
        let (outcome, _) = run(&process, source);

        assert_eq!(outcome.status, ExternalLuaVmRunStatus::Failed);
        assert!(outcome.error.as_deref().is_some_and(|error| error.contains("fixture target is stale")));
        assert_eq!(process.child_reads.load(Ordering::Acquire), 0);

    }

}
