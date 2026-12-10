use std::collections::{HashMap, HashSet};

use anyhow::{Result, anyhow};

use crate::{module::Module, plugin::NativeModule};

pub fn sort_builtins(modules: &[&'static dyn Module]) -> Result<Vec<&'static dyn Module>> {
    topological_sort(
        modules.iter().copied(),
        "module",
        None,
        |m| m.name(),
        |m| m.depends_on(),
    )
}

pub fn sort_dynamic_plugins<T, Dep>(
    plugins: Vec<T>,
    builtin_names: &HashSet<&'static str>,
    name_fn: impl Fn(&T) -> &str,
    deps_fn: impl for<'a> Fn(&'a T) -> &'a [Dep],
) -> Result<Vec<T>>
where
    Dep: AsRef<str> + 'static,
{
    topological_sort(plugins, "plugin", Some(builtin_names), name_fn, deps_fn)
}

pub fn sort_native_modules(
    plugins: Vec<NativeModule>,
    builtin_names: &HashSet<&'static str>,
) -> Result<Vec<NativeModule>> {
    sort_dynamic_plugins(
        plugins,
        builtin_names,
        NativeModule::plugin_name,
        NativeModule::depends_on,
    )
}

fn topological_sort<T, Dep, FName, FDeps>(
    items: impl IntoIterator<Item = T>,
    kind: &str,
    external_deps: Option<&HashSet<&str>>,
    name_fn: FName,
    deps_fn: FDeps,
) -> Result<Vec<T>>
where
    Dep: AsRef<str> + 'static,
    FName: Fn(&T) -> &str,
    FDeps: for<'a> Fn(&'a T) -> &'a [Dep],
{
    struct SortState<'a, T, FDeps> {
        kind: &'a str,
        map: &'a HashMap<String, T>,
        external_deps: Option<&'a HashSet<&'a str>>,
        deps_fn: FDeps,
        visited: HashSet<&'a str>,
        visiting: HashSet<&'a str>,
        order: Vec<String>,
    }

    impl<'a, T, Dep, FDeps> SortState<'a, T, FDeps>
    where
        Dep: AsRef<str> + 'static,
        FDeps: for<'b> Fn(&'b T) -> &'b [Dep],
    {
        fn visit(&mut self, name: &'a str) -> Result<()> {
            if self.external_deps.is_some_and(|ext| ext.contains(name))
                || self.visited.contains(name)
            {
                return Ok(());
            }

            if self.visiting.contains(name) {
                return Err(anyhow!(
                    "circular {} dependency detected involving: '{name}'",
                    self.kind
                ));
            }

            let (key, item) = self
                .map
                .get_key_value(name)
                .ok_or_else(|| anyhow!("missing {} dependency: '{name}'", self.kind))?;

            self.visiting.insert(key.as_str());

            for dep in (self.deps_fn)(item) {
                self.visit(dep.as_ref())?;
            }

            self.visiting.remove(key.as_str());
            self.visited.insert(key.as_str());
            self.order.push(key.clone());

            Ok(())
        }
    }

    let iter = items.into_iter();
    let (lower, _) = iter.size_hint();
    let mut map = HashMap::with_capacity(lower);

    for item in iter {
        let name = name_fn(&item).to_owned();
        if map.insert(name.clone(), item).is_some() {
            return Err(anyhow!("duplicate {kind} name found: '{name}'"));
        }
    }

    let len = map.len();
    let mut state = SortState {
        kind,
        map: &map,
        external_deps,
        deps_fn,
        visited: HashSet::with_capacity(len),
        visiting: HashSet::new(),
        order: Vec::with_capacity(len),
    };

    for name in map.keys() {
        state.visit(name)?;
    }

    Ok(state
        .order
        .into_iter()
        .filter_map(|name| map.remove(&name))
        .collect())
}
