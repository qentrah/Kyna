# Runtime

The native backend embeds Kyna runtime operations in generated code. Mutable arrays, objects, closures and bound methods can share references. The cycle collector tracks weak references to heap nodes, counts internal edges, identifies externally held roots, and breaks unreachable cycles. Exception handling and diagnostic reporting use source locations recorded by the frontend.

Kyna applications import optional services through compiler-owned builtins. The backend includes the matching Rust adapter and dependencies when required. GUI callbacks execute on the application event loop. The interactive evaluator uses the same Kyna runtime values.
