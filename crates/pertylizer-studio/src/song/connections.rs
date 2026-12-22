//! Checks and creates cables and modulation routes.
use super::*;

pub(crate) struct ConnectionCase {
    pub cable: GraphConnection,
}

pub(crate) fn audio_pair(source: &NodeDefinition, target: &NodeDefinition) -> bool {
    matches!(
        (source, target),
        (NodeDefinition::Oscillator(_), NodeDefinition::Filter(_))
            | (NodeDefinition::Filter(_), NodeDefinition::Amplifier(_))
    )
}

fn direct_control_cable(
    source: &NodeDefinition,
    from_port: &str,
    target: &NodeDefinition,
    to_port: &str,
) -> bool {
    matches!(
        (source, from_port, target, to_port),
        (
            NodeDefinition::Lfo(_) | NodeDefinition::Envelope(_),
            "out",
            NodeDefinition::Filter(_),
            "cutoff_cv" | "res_cv"
        ) | (
            NodeDefinition::Lfo(_) | NodeDefinition::Envelope(_),
            "out",
            NodeDefinition::Amplifier(_),
            "cv"
        ) | (
            NodeDefinition::Lfo(_) | NodeDefinition::Envelope(_),
            "out",
            NodeDefinition::Lfo(_),
            "retrigger" | "rate_cv"
        )
    )
}

pub(crate) fn audio_cable(
    graph: &GraphDefinition,
    from: synth_project_v2::identity::NodeId,
    to: synth_project_v2::identity::NodeId,
) -> Result<GraphConnection, Error> {
    use synth_project_v2::graph::GraphEndpoint;
    Ok(GraphConnection {
        graph: graph.id,
        from: GraphEndpoint {
            node: from,
            port: "out".to_owned().try_into()?,
        },
        to: GraphEndpoint {
            node: to,
            port: "in".to_owned().try_into()?,
        },
    })
}

pub(crate) fn check_cable(
    graph: &GraphDefinition,
    cable: &GraphConnection,
) -> Result<(), &'static str> {
    let source = graph
        .nodes
        .iter()
        .find(|n| n.id == cable.from.node)
        .ok_or("Missing source")?;
    let target = graph
        .nodes
        .iter()
        .find(|n| n.id == cable.to.node)
        .ok_or("Missing target")?;
    let is_audio = cable.from.port.as_str() == "out"
        && cable.to.port.as_str() == "in"
        && audio_pair(&source.definition, &target.definition);
    let is_control = direct_control_cable(
        &source.definition,
        cable.from.port.as_str(),
        &target.definition,
        cable.to.port.as_str(),
    );
    if !is_audio && !is_control {
        return Err(
            "Unverified route. Choose Oscillator out → Filter in, Filter out → Amplifier in, \
             or a supported control cable.",
        );
    }
    if is_audio && graph.edges.iter().any(|e| e.to == cable.to) {
        return Err("Audio input already connected. Disconnect its cable first.");
    }
    if graph
        .edges
        .iter()
        .any(|e| e.from == cable.from && e.to == cable.to)
    {
        return Err("This cable already exists.");
    }
    let mut pending = vec![target.id];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(node) = pending.pop() {
        if node == source.id {
            return Err("This cable would create a cycle");
        }
        if seen.insert(node) {
            pending.extend(
                graph
                    .edges
                    .iter()
                    .filter(|e| e.from.node == node)
                    .map(|e| e.to.node),
            );
        }
    }
    Ok(())
}

impl Song {
    pub fn check_connection(&self, cable: &GraphConnection) -> Result<(), &'static str> {
        let initial = self.core.snapshot();
        let graph = initial
            .document()
            .data()
            .instruments
            .iter()
            .map(|i| &i.patch.graph)
            .find(|g| g.id == cable.graph)
            .ok_or("Choose ports in the instrument voice patch")?;
        check_cable(graph, cable)
    }

    /// The route a cable proposal stands for in its instrument's voice patch.
    pub fn route_plan(
        &self,
        cable: &GraphConnection,
    ) -> Result<crate::scripting::matrix::RoutePlan, crate::scripting::matrix::NoRoute> {
        let snapshot = self.core.snapshot();
        let graph = snapshot
            .document()
            .data()
            .instruments
            .iter()
            .map(|i| &i.patch.graph)
            .find(|g| g.id == cable.graph)
            .ok_or(crate::scripting::matrix::NoRoute::Ineligible)?;
        crate::scripting::matrix::plan(graph, cable)
    }

    /// What releasing a cable proposal would do, or why it would do nothing.
    /// A cable the patch does not take may still be a matrix route.
    pub fn cable_hint(&self, cable: &GraphConnection) -> Result<&'static str, &'static str> {
        use crate::scripting::matrix::NoRoute;
        match self.check_connection(cable) {
            Ok(()) => Ok("Release to connect"),
            Err(reason) => match self.route_plan(cable) {
                Ok(_) => Ok("Release to add a Mod matrix route"),
                Err(NoRoute::Refused(why)) => Err(why),
                Err(NoRoute::Ineligible) => Err(reason),
            },
        }
    }

    pub fn connect(&mut self, cable: GraphConnection) -> Result<(), Error> {
        self.check_connection(&cable)?;
        let initial = self.core.snapshot();
        let preview = self
            .core
            .preview_connection(initial.revision().expected(), cable)
            .map_err(|d| format!("Connection preview: {d:?}"))?;
        self.apply(ProjectOperation::Graph(GraphEdit::Connect(
            preview.connection().clone(),
        )))
    }
}
