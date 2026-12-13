"""Compare Cargo metadata to the architecture contract and compute affected packages."""
from pathlib import Path


def validate_graph(rules, metadata, root):
    edges = rules["workspaceDependencies"]
    packages = {p["name"]: p for p in metadata["packages"]}
    if set(packages) != set(edges):
        raise ValueError(f"Review workspace rules for {set(packages) ^ set(edges)}")
    features = rules["optionalHosts"]
    hosts = {host for group in features.values() for host in group}
    if hosts != set(edges["kyna-runtime"]) or any(edges[host] for host in hosts):
        raise ValueError("Runtime hosts must be independent leaves")
    packaging = rules["packagingInputs"]
    if (set(packaging) != {"kyna-compiler"}
            or sorted(packaging["kyna-compiler"]) != sorted(hosts)):
        raise ValueError("Compiler packaging must include each optional host exactly once")
    policy = rules["workspaceFeatures"]
    enabled = policy["dependencyFeatures"]
    if any(owner not in edges or not set(targets) <= set(edges[owner])
           for owner, targets in enabled.items()):
        raise ValueError("Dependency features reference an unknown edge")
    if not set(policy["forwarding"]) <= (set(edges) - {"kyna-runtime"}):
        raise ValueError("Feature forwarding must name a workspace owner outside the runtime")
    for name, package in packages.items():
        expected = set(edges[name])
        actual = set()
        for dep in package["dependencies"]:
            target = dep["name"]
            if not dep.get("path") and target not in packages:
                continue
            if target not in expected or target not in packages:
                raise ValueError(f"Forbidden dependency {name} -> {target}")
            directory = root / "crates" / target
            if not dep.get("path") or Path(dep["path"]).resolve() != directory.resolve():
                raise ValueError(f"Wrong workspace path for {name} -> {target}")
            if dep.get("kind") or dep.get("target") or dep.get("rename") or target in actual:
                raise ValueError(f"Unexpected dependency declaration {name} -> {target}")
            if dep["optional"] != (target in hosts):
                raise ValueError(f"Changed optional boundary {name} -> {target}")
            allowed = enabled.get(name, {}).get(target, [])
            if (sorted(dep["features"]) != sorted(allowed)
                    or dep["uses_default_features"] != policy["useDefaultFeatures"]):
                raise ValueError(f"Dependency features changed for {name} -> {target}")
            actual.add(target)
        if expected != actual:
            raise ValueError(f"{name} is missing dependencies {sorted(expected - actual)}")
        if name != "kyna-runtime":
            forwarding = policy["forwarding"].get(name, {})
            if ({k: sorted(v) for k, v in package["features"].items()}
                    != {k: sorted(v) for k, v in forwarding.items()}):
                raise ValueError(f"Feature forwarding changed for {name}")
    runtime = packages["kyna-runtime"]["features"]
    expected_features = {key: sorted("dep:" + name for name in group)
                         for key, group in features.items()}
    if {key: sorted(values) for key, values in runtime.items()} != expected_features:
        raise ValueError("Runtime features differ from optionalHosts in rules.json")
    # Include build-time consumption when checking for cycles.
    for owner in edges:
        impacted(rules, owner)


def impacted(rules, owner):
    """Return the owner followed by consumers in dependency-first order."""
    graph = {name: set(deps) for name, deps in rules["workspaceDependencies"].items()}
    for name, deps in rules["packagingInputs"].items():
        if name not in graph or not set(deps) <= graph.keys():
            raise ValueError(f"Unknown packaging input or owner for {name}")
        graph[name].update(deps)
    if owner not in graph:
        raise ValueError(f"Unknown owner {owner}")
    selected = {owner}
    order = []
    while graph:
        ready = sorted(name for name, deps in graph.items() if not (deps & graph.keys()))
        if not ready:
            raise ValueError(f"Dependency cycle involving {sorted(graph)}")
        for name in ready:
            if name in selected or graph[name] & selected:
                selected.add(name)
                order.append(name)
            del graph[name]
    return order
