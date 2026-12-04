//! algo_trace: closed-form checks of the pure step generators and of the tool through its interface.
use prayog_tools::tools::algo_trace::{binary_search, bubble_sort, insertion_sort, linear_search, run_steps, selection_sort, stack_steps, Step};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().map(|e| e.to_string()).unwrap_or_else(|| panic!("{tool} should fail"))
}
fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}

const A: [f64; 6] = [5.0, 2.0, 9.0, 1.0, 5.0, 6.0];
const SORTED: [f64; 6] = [1.0, 2.0, 5.0, 5.0, 6.0, 9.0];

#[test]
fn bubble_sort_counts() {
    let p = run_steps(&A, &bubble_sort(&A)).unwrap();
    assert_eq!(p.array, SORTED);
    // inversions: (5,2) (5,1) (2,1) (9,1) (9,5) (9,6)
    assert_eq!(p.swaps, 6);
    assert!(p.comparisons <= 6 * 5 / 2, "{}", p.comparisons);
}

#[test]
fn sorted_input_has_no_swaps() {
    let p = run_steps(&SORTED, &bubble_sort(&SORTED)).unwrap();
    assert_eq!(p.swaps, 0);
    assert_eq!(p.array, SORTED);
}

#[test]
fn other_sorts_agree() {
    let ins = run_steps(&A, &insertion_sort(&A)).unwrap();
    assert_eq!(ins.array, SORTED);
    assert_eq!(ins.swaps, 6, "adjacent swaps = inversions");
    let sel = run_steps(&A, &selection_sort(&A)).unwrap();
    assert_eq!(sel.array, SORTED);
    assert!(sel.swaps <= 5, "{}", sel.swaps);
}

#[test]
fn swap_steps_reproduce_result() {
    for steps in [bubble_sort(&A), insertion_sort(&A), selection_sort(&A)] {
        let mut v = A.to_vec();
        for st in &steps {
            if let Step::Swap(i, j) = st {
                v.swap(*i, *j);
            }
        }
        assert_eq!(v, SORTED);
    }
}

#[test]
fn binary_search_finds_and_misses() {
    let a = [1.0, 3.0, 5.0, 7.0, 9.0, 11.0];
    let (st, f) = binary_search(&a, 7.0).unwrap();
    assert_eq!(f, Some(3));
    let p = run_steps(&a, &st).unwrap();
    assert!(p.comparisons <= 3, "{}", p.comparisons);
    // probes by hand: mid = 2 (5), 4 (9), 3 (7)
    let probes: Vec<usize> = st.iter().filter_map(|x| if let Step::Compare(i, _) = x { Some(*i) } else { None }).collect();
    assert_eq!(probes, vec![2, 4, 3]);
    assert_eq!(binary_search(&a, 4.0).unwrap().1, None);
    assert!(binary_search(&A, 5.0).is_err(), "unsorted input");
    assert_eq!(linear_search(&A, 9.0).1, Some(2));
    assert_eq!(linear_search(&A, 4.0).1, None);
}

#[test]
fn stack_ops() {
    let ops: Vec<String> = ["push 3", "push 5", "pop", "push 8"].iter().map(|s| s.to_string()).collect();
    let p = run_steps(&[], &stack_steps(&ops).unwrap()).unwrap();
    assert_eq!(p.stack, vec![3.0, 8.0]);
    assert_eq!(p.max_stack, 2);
    let bad = stack_steps(&["pop".to_string()]).unwrap();
    assert!(run_steps(&[], &bad).unwrap_err().contains("empty"));
}

#[test]
fn tool_bubble_sort() {
    let mut s = setup();
    let o = run(&mut s, "algo_trace", json!({"array": A, "algorithm": "bubble_sort", "id": "bs"}));
    assert_eq!(o.data["result"], json!([1.0, 2.0, 5.0, 5.0, 6.0, 9.0]));
    assert_eq!(o.data["swaps"], 6);
    assert!(o.data["found_index"].is_null());
    for id in ["bs", "bs_c0_0", "bs_v5_0", "bs_ix3", "bs_pj", "bs_pj_t", "bs_cap0"] {
        assert!(has(&s, id), "{id}");
    }
}

#[test]
fn tool_searches() {
    let mut s = setup();
    let o = run(&mut s, "algo_trace", json!({"array": [1, 3, 5, 7, 9, 11], "algorithm": "binary_search", "target": 7}));
    assert_eq!(o.data["found_index"], 3);
    assert!(o.data["comparisons"].as_u64().unwrap() <= 3);
    let o = run(&mut s, "algo_trace", json!({"array": [1, 3, 5, 7, 9, 11], "algorithm": "binary_search", "target": 4}));
    assert!(o.data["found_index"].is_null());
    assert!(fail(&mut s, "algo_trace", json!({"array": A, "algorithm": "binary_search", "target": 5})).contains("sorted"));
    assert!(fail(&mut s, "algo_trace", json!({"array": A, "algorithm": "linear_search"})).contains("target"));
}

#[test]
fn tool_stack() {
    let mut s = setup();
    let o = run(&mut s, "algo_trace", json!({"array": [3, 5, 8], "algorithm": "stack", "ops": ["push 3", "push 5", "pop", "push 8"]}));
    assert_eq!(o.data["result"], json!([3.0, 8.0]));
    assert!(fail(&mut s, "algo_trace", json!({"algorithm": "stack", "ops": ["pop"]})).contains("empty"));
    run(&mut s, "algo_trace", json!({"algorithm": "stack", "ops": ["push 1"], "id": "only"}));
}

#[test]
fn custom_and_limits() {
    let mut s = setup();
    let o = run(&mut s, "algo_trace", json!({"array": [4, 1], "algorithm": "custom", "bars": true, "steps": [{"compare": [0, 1]}, {"swap": [0, 1]}, {"set": [0, 7]}, {"pointer": {"name": "i", "at": 1}}, {"mark": [0, 1]}, {"note": "done"}]}));
    assert_eq!(o.data["result"], json!([7.0, 4.0]));
    assert_eq!(o.data["steps"], 6);
    assert!(fail(&mut s, "algo_trace", json!({"array": [4, 1], "algorithm": "custom", "steps": [{"compare": [0, 2]}]})).contains("out of range"));
    assert!(fail(&mut s, "algo_trace", json!({"array": [4, 1], "algorithm": "custom", "steps": [{"swap": [0, 1], "pop": true}]})).contains("exactly one"));
    let big: Vec<f64> = (0..24).rev().map(f64::from).collect();
    assert!(fail(&mut s, "algo_trace", json!({"array": big, "algorithm": "bubble_sort"})).contains("max_steps"));
    assert!(fail(&mut s, "algo_trace", json!({"array": A, "algorithm": "bubble_sort", "max_steps": 5})).contains("max_steps"));
    assert!(fail(&mut s, "algo_trace", json!({"array": A, "algorithm": "bubble_sort", "max_steps": 401})).contains("max_steps"));
    let s25: Vec<f64> = (0..25).map(f64::from).collect();
    assert!(call(&mut s, "algo_trace", json!({"array": s25, "algorithm": "linear_search", "target": 1})).is_err());
}
