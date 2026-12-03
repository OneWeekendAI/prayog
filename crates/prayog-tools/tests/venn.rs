//! venn: closed-form set-algebra checks through the tool interface.
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, args: Value) -> String {
    call(s, "venn", args).err().expect("should fail").to_string()
}
fn u(o: &Outcome, k: &str) -> u64 {
    o.data[k].as_u64().unwrap_or_else(|| panic!("{k} missing in {}", o.data))
}
fn reg(o: &Outcome, k: &str) -> u64 {
    o.data["regions"][k].as_u64().unwrap_or_else(|| panic!("region {k} missing"))
}
fn shaded(o: &Outcome) -> BTreeSet<String> {
    o.data["shaded_elements"].as_array().unwrap().iter().map(|v| v.to_string()).collect()
}
fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}
fn range(a: i32, b: i32) -> Vec<i32> {
    (a..=b).collect()
}

#[test]
fn two_sets_inclusion_exclusion() {
    let mut s = setup();
    let o = run(&mut s, "venn", json!({"sets": {"A": [1, 2, 3, 4], "B": [3, 4, 5]}, "shade": "A&B", "id": "v"}));
    assert_eq!(u(&o, "union_size"), 5);
    assert_eq!(u(&o, "intersection_size"), 2);
    assert_eq!(o.data["shaded_count"], 2);
    assert_eq!((reg(&o, "A"), reg(&o, "B"), reg(&o, "AB")), (2, 1, 2));
    // |A| + |B| - |A and B| = |A or B|
    assert_eq!(4 + 3 - u(&o, "intersection_size"), u(&o, "union_size"));
    let d = run(&mut s, "venn", json!({"sets": {"A": [1, 2, 3, 4], "B": [3, 4, 5]}, "shade": "A-B"}));
    assert_eq!(d.data["shaded_count"], 2);
    assert_eq!(d.data["shaded_elements"], json!([1, 2]));
    let un = run(&mut s, "venn", json!({"sets": {"A": [1, 2, 3, 4], "B": [3, 4, 5]}, "shade": "A|B"}));
    assert_eq!(un.data["shaded_count"], 5);
    assert!(has(&s, "v_cA") && has(&s, "v_sh_AB") && has(&s, "v_lB"));
}

#[test]
fn three_sets_closed_form() {
    let mut s = setup();
    // strings of numbers read as numbers
    let sets = json!({"A": range(1, 6).iter().map(|x| x.to_string()).collect::<Vec<_>>(), "B": range(4, 9), "C": range(6, 11)});
    let o = run(&mut s, "venn", json!({"sets": sets, "shade": "A&B&C"}));
    assert_eq!(u(&o, "union_size"), 11);
    assert_eq!(u(&o, "intersection_size"), 1);
    assert_eq!(o.data["shaded_elements"], json!([6]));
    let sum: u64 = o.data["regions"].as_object().unwrap().values().map(|v| v.as_u64().unwrap()).sum();
    assert_eq!(sum, 11);
    assert_eq!((reg(&o, "A"), reg(&o, "B"), reg(&o, "C"), reg(&o, "AB"), reg(&o, "AC"), reg(&o, "BC"), reg(&o, "ABC")), (3, 0, 2, 2, 0, 3, 1));
    // |A|+|B|+|C| - |AB| - |AC| - |BC| + |ABC| = |union|; pairwise intersections are region sums
    let (ab, ac, bc) = (reg(&o, "AB") + reg(&o, "ABC"), reg(&o, "AC") + reg(&o, "ABC"), reg(&o, "BC") + reg(&o, "ABC"));
    assert_eq!((ab, ac, bc), (3, 1, 4));
    assert_eq!(6 + 6 + 6 - ab - ac - bc + 1, 11);
    let d = run(&mut s, "venn", json!({"sets": {"A": range(1, 6), "B": range(4, 9), "C": range(6, 11)}, "shade": "(A|B)-C"}));
    assert_eq!(d.data["shaded_elements"], json!([1, 2, 3, 4, 5]));
    assert_eq!(d.data["shaded_regions"], json!(["A", "B", "AB"]));
}

#[test]
fn de_morgan_and_complement() {
    let mut s = setup();
    let sets = json!({"A": [1, 2, 3, 4], "B": [3, 4, 5, 6]});
    let uni: Vec<i32> = range(1, 12);
    let a = run(&mut s, "venn", json!({"sets": sets, "universe": uni, "shade": "(A|B)'"}));
    let b = run(&mut s, "venn", json!({"sets": sets, "universe": uni, "shade": "A'&B'"}));
    let c = run(&mut s, "venn", json!({"sets": sets, "universe": uni, "shade": "!A & !B"}));
    assert_eq!(shaded(&a), shaded(&b));
    assert_eq!(shaded(&a), shaded(&c));
    assert_eq!(a.data["shaded_count"], 6);
    assert_eq!(a.data["outside"], 6);
    assert_eq!(a.data["shaded_regions"], json!(["outside"]));
    let n = run(&mut s, "venn", json!({"sets": sets, "universe": uni, "shade": "(A&B)'"}));
    let m = run(&mut s, "venn", json!({"sets": sets, "universe": uni, "shade": "A'|B'"}));
    assert_eq!(shaded(&n), shaded(&m));
    // complement of A in 1..12 has 12 - |A| elements
    let ca = run(&mut s, "venn", json!({"sets": sets, "universe": uni, "shade": "A'"}));
    assert_eq!(ca.data["shaded_count"], 12 - 4);
    assert_eq!(u(&ca, "universe_size"), 12);
}

#[test]
fn complement_defaults_to_union() {
    let mut s = setup();
    let o = run(&mut s, "venn", json!({"sets": {"A": [1, 2, 3, 4], "B": [3, 4, 5]}, "shade": "A'"}));
    assert_eq!(o.data["shaded_elements"], json!([5]));
    assert_eq!(o.data["shaded_regions"], json!(["B"]));
}

#[test]
fn counts_and_elements_drawn() {
    let mut s = setup();
    let o = run(&mut s, "venn", json!({"sets": {"A": range(1, 6), "B": range(4, 9), "C": range(6, 11)}, "show_counts": true, "universe": range(1, 12), "id": "v"}));
    assert!(has(&s, "v_n_ABC") && has(&s, "v_n_A") && has(&s, "v_n_out") && has(&s, "v_u"));
    assert!(!has(&s, "v_e1"));
    assert_eq!(o.data["outside"], 1);
    let o2 = run(&mut s, "venn", json!({"sets": {"A": [1, 2], "B": [2, 3]}, "id": "w"}));
    assert!(has(&s, "w_e3") && !has(&s, "w_e4"));
    assert!(o2.warnings.is_empty(), "{:?}", o2.warnings);
}

#[test]
fn errors() {
    let mut s = setup();
    let ok = json!({"A": [1, 2], "B": [2, 3]});
    assert!(fail(&mut s, json!({"sets": {"A": [1], "B": [2], "C": [3], "D": [4]}})).contains("2 or 3 sets"));
    assert!(fail(&mut s, json!({"sets": {"A": [1]}})).contains("2 or 3 sets"));
    assert!(fail(&mut s, json!({"sets": ok, "shade": "A&C"})).contains("unknown set"));
    assert!(fail(&mut s, json!({"sets": ok, "shade": "(A|B"})).contains("unbalanced"));
    assert!(fail(&mut s, json!({"sets": ok, "shade": "A|B)"})).contains("unbalanced"));
    assert!(fail(&mut s, json!({"sets": ok, "shade": ""})).contains("empty"));
    assert!(fail(&mut s, json!({"sets": ok, "shade": "A&"})).contains("ends too early"));
    assert!(fail(&mut s, json!({"sets": {"A": [], "B": [1]}})).contains("empty"));
    assert!(fail(&mut s, json!({"sets": {"A": [1], "X": [1]}})).contains("unknown set name"));
    assert!(fail(&mut s, json!({"sets": {"A": [true], "B": [1]}})).contains("number or a string"));
}

#[test]
fn region_geometry_is_exact() {
    use prayog_tools::tools::venn::{point_mask, region_loops, Circ};
    let c = [Circ { c: (-50.0, 0.0), r: 100.0 }, Circ { c: (50.0, 0.0), r: 100.0 }];
    // lens (mask 3): area of two circles at distance d = 100, r = 100: 2 r^2 acos(d/2r) - (d/2) sqrt(4r^2 - d^2)
    let lens = &region_loops(&c, 3)[0];
    let area = (0..lens.len()).map(|i| { let (a, b) = (lens[i], lens[(i + 1) % lens.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>().abs() / 2.0;
    let exact = 2.0 * 1e4 * 0.5f64.acos() - 50.0 * (4e4f64 - 1e4).sqrt();
    assert!((area - exact).abs() / exact < 2e-3, "{area} vs {exact}");
    assert_eq!(point_mask(&c, (0.0, 0.0)), 3);
    assert_eq!(region_loops(&c, 0).len(), 1);
    assert_eq!(region_loops(&c, 1).len(), 1);
}
