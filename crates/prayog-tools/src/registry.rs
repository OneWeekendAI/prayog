//! The tool registry: every tool is data (name, toolset, tier, description, schema, example, function).
use crate::outcome::{Outcome, Result, ToolError};
use crate::session::Session;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::sync::OnceLock;

pub type RunFn = fn(&mut Session, Value) -> Result<Outcome>;

pub struct ToolDef {
    pub name: &'static str,
    /// Compartment: core, object, style, number ...
    pub toolset: &'static str,
    pub tier: u8,
    pub description: &'static str,
    /// Example arguments as JSON text.
    pub example: &'static str,
    pub schema: fn() -> Value,
    /// Parses arguments without running (used to test examples).
    pub check_args: fn(Value) -> Result<()>,
    /// `None` for tools the host runs itself (rendering, CAS).
    pub run: Option<RunFn>,
}

pub fn parse_args<T: DeserializeOwned>(v: Value) -> Result<T> {
    let v = if v.is_null() { Value::Object(Default::default()) } else { v };
    serde_json::from_value(v).map_err(|e| ToolError(format!("invalid arguments: {e} (call help with this tool's name for its schema and an example)")))
}

pub fn schema_of<T: JsonSchema>() -> Value {
    serde_json::to_value(schemars::schema_for!(T)).unwrap_or(Value::Null)
}

/// `tool!(name, toolset, tier, description, ArgsType, example_json, handler_fn)`
#[macro_export]
macro_rules! tool {
    ($name:expr, $set:expr, $tier:expr, $desc:expr, $args:ty, $ex:expr, $f:path) => {
        $crate::registry::ToolDef {
            name: $name,
            toolset: $set,
            tier: $tier,
            description: $desc,
            example: $ex,
            schema: $crate::registry::schema_of::<$args>,
            check_args: |v| $crate::registry::parse_args::<$args>(v).map(|_| ()),
            run: Some(|s, v| {
                let a = $crate::registry::parse_args::<$args>(v)?;
                $f(s, a)
            }),
        }
    };
}

/// A tool whose arguments are described here but which the host executes.
#[macro_export]
macro_rules! host_tool {
    ($name:expr, $set:expr, $tier:expr, $desc:expr, $args:ty, $ex:expr) => {
        $crate::registry::ToolDef {
            name: $name,
            toolset: $set,
            tier: $tier,
            description: $desc,
            example: $ex,
            schema: $crate::registry::schema_of::<$args>,
            check_args: |v| $crate::registry::parse_args::<$args>(v).map(|_| ()),
            run: None,
        }
    };
}

pub fn registry() -> &'static [ToolDef] {
    static R: OnceLock<Vec<ToolDef>> = OnceLock::new();
    R.get_or_init(|| {
        let mut v = Vec::new();
        v.extend(crate::tools::core::defs());
        v.extend(crate::tools::legacy::defs());
        v.extend(crate::tools::lint::defs());
        v.extend(crate::tools::check_geometry::defs());
        v.extend(crate::tools::object::defs());
        v.extend(crate::tools::style::defs());
        v.extend(crate::tools::number::defs());
        v.extend(crate::tools::shape::defs());
        v.extend(crate::tools::shape_plus::defs());
        v.extend(crate::tools::text::defs());
        v.extend(crate::tools::text_plus::defs());
        v.extend(crate::tools::layout::defs());
        v.extend(crate::tools::layout_plus::defs());
        v.extend(crate::tools::diagram::defs());
        v.extend(crate::tools::group::defs());
        v.extend(crate::tools::icon::defs());
        v.extend(crate::tools::anim::defs());
        v.extend(crate::tools::anim_plus::defs());
        v.extend(crate::tools::timeline::defs());
        v.extend(crate::tools::timeline_plus::defs());
        v.extend(crate::tools::graph::defs());
        v.extend(crate::tools::graph_plus::defs());
        v.extend(crate::tools::graph_field::defs());
        v.extend(crate::tools::linear::defs());
        v.extend(crate::tools::chart::defs());
        v.extend(crate::tools::stats::defs());
        v.extend(crate::tools::matrix::defs());
        v.extend(crate::tools::fields::defs());
        v.extend(crate::tools::network::defs());
        v.extend(crate::tools::venn::defs());
        v.extend(crate::tools::argand::defs());
        v.extend(crate::tools::sequence::defs());
        v.extend(crate::tools::number_theory::defs());
        v.extend(crate::tools::combinatorics::defs());
        v.extend(crate::tools::algo_trace::defs());
        v.extend(crate::tools::world3d::defs());
        v.extend(crate::tools::solid3d::defs());
        v.extend(crate::tools::surface3d::defs());
        v.extend(crate::tools::curve3d::defs());
        v.extend(crate::tools::revolve3d::defs());
        v.extend(crate::tools::net3d::defs());
        v.extend(crate::tools::double_integral3d::defs());
        v.extend(crate::tools::vector3d::defs());
        v.extend(crate::tools::algebra::defs());
        v.extend(crate::tools::conic::defs());
        v.extend(crate::tools::function_map::defs());
        v.extend(crate::tools::tiles::defs());
        v.extend(crate::tools::prims::defs());
        v.extend(crate::tools::math::defs());
        v.extend(crate::tools::math_plus::defs());
        v.extend(crate::tools::geo::defs());
        v.extend(crate::tools::recipes::defs());
        v.extend(crate::tools::lesson::defs());
        v.extend(crate::tools::physics::defs());
        v.extend(crate::tools::chem_periodic::defs());
        v.extend(crate::tools::chem_config::defs());
        v.extend(crate::tools::chem_reaction::defs());
        v.extend(crate::tools::chem_energy::defs());
        v.extend(crate::tools::chem_kinetics::defs());
        v.extend(crate::tools::chem_equilibrium::defs());
        v.extend(crate::tools::chem_acidbase::defs());
        v.extend(crate::tools::chem_solutions::defs());
        v.extend(crate::tools::chem_cell::defs());
        v.extend(crate::tools::chem_molecule::defs());
        v.extend(crate::tools::chem_orbital::defs());
        v.extend(crate::tools::chem_lattice::defs());
        v.extend(crate::tools::chem_isomer::defs());
        v.extend(crate::tools::chem_functional::defs());
        v.extend(crate::tools::chem_mechanism::defs());
        v.extend(crate::tools::chem_bonding::defs());
        v.extend(crate::tools::chem_imf::defs());
        v.extend(crate::tools::chem_phase::defs());
        v.extend(crate::tools::chem_spectra::defs());
        v.extend(crate::tools::output::defs());
        v.extend(crate::tools::narration::defs());
        v
    })
}

pub fn find_tool(name: &str) -> Option<&'static ToolDef> {
    registry().iter().find(|t| t.name == name)
}

/// Toolset names in registry order, with their tool counts.
pub fn toolsets() -> Vec<(&'static str, usize)> {
    let mut out: Vec<(&'static str, usize)> = Vec::new();
    for t in registry() {
        match out.iter_mut().find(|(n, _)| *n == t.toolset) {
            Some(e) => e.1 += 1,
            None => out.push((t.toolset, 1)),
        }
    }
    out
}

/// Run a registry tool on the session. Fails when its toolset is off or the host must run it.
pub fn call(session: &mut Session, name: &str, args: Value) -> Result<Outcome> {
    let def = find_tool(name).ok_or_else(|| ToolError(format!("unknown tool `{name}` (call help for the list)")))?;
    if !session.enabled.contains(def.toolset) {
        return Err(ToolError(format!(
            "tool `{name}` is in the `{0}` toolset, which is off. Call toolsets_enable([\"{0}\"]) first",
            def.toolset
        )));
    }
    let run = def.run.ok_or_else(|| ToolError(format!("`{name}` is run by the host application, not the session")))?;
    session.current_tool = name.to_string();
    let look = crate::tools::plot_look::wanted(name, &args);
    let look_args = if look { Some(args.clone()) } else { None };
    let has_plates = session.scene()["objects"].as_array().is_some_and(|o| o.iter().any(|x| x.get("plate_of").is_some()));
    if look || has_plates {
        // the 2.5D plot look (panel under the axes, shadows) and the panels' reveals following their axes: one undo step with the tool's own edits
        return session.batch(name, |s| {
            let out = run(s, args)?;
            // a failing decoration never fails the tool
            if let Some(la) = &look_args {
                let _ = s.edit(|d| {
                    crate::tools::plot_look::decorate_for(d, name, la, &out.created);
                    Ok(())
                });
            }
            if crate::tools::plot_look::plates_need_sync(s.doc()) {
                let _ = s.edit(|d| {
                    crate::tools::plot_look::sync_plates(d);
                    Ok(())
                });
            }
            Ok(out)
        });
    }
    run(session, args)
}

/// A tier-N tool calling a tier < N tool. Skips the toolset switch (composites bring their own parts),
/// enforces the tier rule, and records the call in `session.trace`.
pub fn call_nested(session: &mut Session, caller: &str, name: &str, args: Value) -> Result<Outcome> {
    let def = find_tool(name).ok_or_else(|| ToolError(format!("unknown tool `{name}`")))?;
    let me = find_tool(caller).ok_or_else(|| ToolError(format!("unknown caller `{caller}`")))?;
    // one sideways exception: the timeline composers (sequence, parallel, stagger, beat) may run any tier-2 step tool
    // (see `is_step_tool`: anim_pulse, rearrange, function_box, grid_transform ...) as steps. Those never call the composers back.
    let sideways = me.toolset == "timeline" && me.tier == 2 && def.tier == 2 && crate::tools::timeline_plus::is_step_tool(def);
    if def.tier >= me.tier && !sideways {
        return Err(ToolError(format!("`{caller}` (tier {}) may only call lower tiers, not `{name}` (tier {})", me.tier, def.tier)));
    }
    let run = def.run.ok_or_else(|| ToolError(format!("`{name}` is run by the host application")))?;
    let saved = std::mem::replace(&mut session.current_tool, name.to_string());
    let out = run(session, args);
    session.current_tool = saved;
    let out = out.map_err(|e| ToolError(format!("{name}: {e}")))?;
    session.trace.push(crate::session::NestedCall { caller: caller.into(), callee: name.into(), created: out.created.clone(), changed: out.changed.clone() });
    Ok(out)
}
