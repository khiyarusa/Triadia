use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::agent::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    slice_project("proj-s30-bus", "دستیار", "Agent bus")
}

fn plan(req: &str) -> AgentPlan {
    plan_from_request(&proj(), req, "en").unwrap().plan
}

#[test]
fn save_approve_progress_reject_and_undo_exact_inverses() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let p = plan("add a platform and a light");
    // Agent actor saving a plan draft needs no broad confirmation; scene stays identical.
    bus.apply(
        Actor::agent("agent_plan", 4),
        Command::SaveAgentPlan { plan: p.clone() },
        true,
    )
    .unwrap();
    assert_eq!(bus.project().agent.plans.len(), 1);
    assert_eq!(bus.project().scenes[0].nodes.len(), 16);
    let after_draft = bus.project_hash();
    // Progress before approval rejected.
    let err = bus
        .apply(
            Actor::user(),
            Command::UpdateAgentProgress {
                plan_id: p.id.clone(),
                plan_status: "running".into(),
                step_id: p.steps[0].id.clone(),
                step_status: "done".into(),
                error_fa: String::new(),
                error_en: String::new(),
                result_hash: String::new(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "AGENT_PLAN_APPROVAL");
    assert_eq!(bus.project_hash(), after_draft);
    // Approve + preview diff for assistant plan.
    let diff = bus
        .preview(&Command::ApproveAgentPlan {
            plan_id: p.id.clone(),
        })
        .unwrap();
    assert!(diff.human_en.join(" ").contains("Assistant plans change"));
    bus.apply(
        Actor::user(),
        Command::ApproveAgentPlan {
            plan_id: p.id.clone(),
        },
        true,
    )
    .unwrap();
    assert!(bus.project().agent.plan(&p.id).unwrap().approved);
    // Update plan via agent requires confirmation + audited cost, then re-approval.
    let mut edited = bus.project().agent.plan(&p.id).unwrap().clone();
    edited.steps[0].title_en = "Edited platform".into();
    let err = bus
        .apply(
            Actor::agent("agent_edit_plan", 5),
            Command::UpdateAgentPlan {
                plan: edited.clone(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    bus.apply(
        Actor::agent("agent_edit_plan", 5),
        Command::UpdateAgentPlan {
            plan: edited.clone(),
        },
        true,
    )
    .unwrap();
    assert_eq!(bus.project().agent.plan(&p.id).unwrap().status, "draft");
    assert!(!bus.project().agent.plan(&p.id).unwrap().approved);
    // Reject allowed on draft.
    bus.apply(
        Actor::user(),
        Command::RejectAgentPlan {
            plan_id: p.id.clone(),
        },
        true,
    )
    .unwrap();
    assert_eq!(bus.project().agent.plan(&p.id).unwrap().status, "rejected");
    // Undo chain restores exact initial hash.
    while bus.undo().is_ok() {}
    assert_eq!(bus.project_hash(), before);
    // Inverse replay for SaveAgentPlan restores exact hash.
    let mut p2 = proj();
    let h0 = content_hash(&p2).unwrap();
    let inv = apply_command(&mut p2, &Command::SaveAgentPlan { plan: p.clone() }).unwrap();
    for i in inv.into_iter().rev() {
        apply_command(&mut p2, &i).unwrap();
    }
    assert_eq!(content_hash(&p2).unwrap(), h0);
    // Running step batch with progress is atomic and undo exact.
    let mut bus2 = CommandBus::new(proj());
    bus2.apply(
        Actor::user(),
        Command::SaveAgentPlan { plan: p.clone() },
        true,
    )
    .unwrap();
    bus2.apply(
        Actor::user(),
        Command::ApproveAgentPlan {
            plan_id: p.id.clone(),
        },
        true,
    )
    .unwrap();
    let h_pre = bus2.project_hash();
    let cmd: Command = serde_json::from_value(p.steps[0].commands[0].clone()).unwrap();
    bus2.apply_batch(
        Actor::agent("add_primitive", 10),
        vec![
            cmd,
            Command::UpdateAgentProgress {
                plan_id: p.id.clone(),
                plan_status: "running".into(),
                step_id: p.steps[0].id.clone(),
                step_status: "done".into(),
                error_fa: String::new(),
                error_en: String::new(),
                result_hash: String::new(),
            },
        ],
        true,
        None,
    )
    .unwrap();
    assert_eq!(bus2.project().scenes[0].nodes.len(), 17);
    assert_eq!(
        bus2.project().agent.plan(&p.id).unwrap().steps[0].status,
        "done"
    );
    bus2.undo().unwrap();
    assert_eq!(bus2.project_hash(), h_pre);
}

#[test]
fn retry_failed_step_and_bilingual_errors() {
    let mut bus = CommandBus::new(proj());
    let p = plan("add a platform");
    bus.apply(
        Actor::user(),
        Command::SaveAgentPlan { plan: p.clone() },
        true,
    )
    .unwrap();
    bus.apply(
        Actor::user(),
        Command::ApproveAgentPlan {
            plan_id: p.id.clone(),
        },
        true,
    )
    .unwrap();
    // Mark failed progress.
    bus.apply(
        Actor::user(),
        Command::UpdateAgentProgress {
            plan_id: p.id.clone(),
            plan_status: "failed".into(),
            step_id: p.steps[0].id.clone(),
            step_status: "failed".into(),
            error_fa: "خطای آزمایشی".into(),
            error_en: "Test failure".into(),
            result_hash: String::new(),
        },
        true,
    )
    .unwrap();
    assert_eq!(bus.project().agent.plan(&p.id).unwrap().status, "failed");
    let h_before = bus.project_hash();
    bus.apply(
        Actor::user(),
        Command::RetryAgentStep {
            plan_id: p.id.clone(),
            step_id: p.steps[0].id.clone(),
        },
        true,
    )
    .unwrap();
    let pl = bus.project().agent.plan(&p.id).unwrap();
    assert_eq!(pl.status, "approved");
    assert_eq!(pl.steps[0].status, "pending");
    assert!(pl.steps[0].error_en.is_empty());
    // Unknown plan/step errors bilingual + hash unchanged.
    let h = bus.project_hash();
    let e1 = bus
        .apply(
            Actor::user(),
            Command::ApproveAgentPlan {
                plan_id: "missing".into(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(e1.code, "AGENT_PLAN_APPROVAL");
    assert!(!e1.message_fa.is_empty() && !e1.message_en.is_empty());
    assert_eq!(bus.project_hash(), h);
    let e2 = bus
        .apply(
            Actor::user(),
            Command::RetryAgentStep {
                plan_id: p.id.clone(),
                step_id: "nope".into(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(e2.code, "AGENT_STEP_NOT_FOUND");
    let e3 = bus
        .apply(
            Actor::user(),
            Command::SaveAgentPlan { plan: p.clone() },
            true,
        )
        .unwrap_err();
    assert_eq!(e3.code, "AGENT_PLAN_EXISTS");
    let _ = h_before;
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5))]
    #[test]
    fn property_random_agent_commands_undo_redo_exact(ops in prop::collection::vec((0u8..5, 0u64..100), 1..8)) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        let p = plan("add a platform and a light");
        let mut hashes = vec![bus.project_hash()];
        for (kind, seed) in ops {
            match kind {
                0 => {
                    let _ = bus.apply(Actor::user(), Command::SaveAgentPlan { plan: p.clone() }, true);
                }
                1 => {
                    let _ = bus.apply(Actor::user(), Command::ApproveAgentPlan { plan_id: p.id.clone() }, true);
                }
                2 => {
                    let _ = bus.apply(Actor::user(), Command::RejectAgentPlan { plan_id: p.id.clone() }, true);
                }
                3 => {
                    let ss = if seed % 2 == 0 { "running" } else { "done" };
                    let _ = bus.apply(Actor::user(), Command::UpdateAgentProgress {
                        plan_id: p.id.clone(), plan_status: ss.into(),
                        step_id: p.steps[0].id.clone(), step_status: "done".into(),
                        error_fa: String::new(), error_en: String::new(), result_hash: String::new(),
                    }, true);
                }
                _ => {
                    let _ = bus.apply(Actor::user(), Command::RetryAgentStep { plan_id: p.id.clone(), step_id: p.steps[0].id.clone() }, true);
                }
            }
            hashes.push(bus.project_hash());
        }
        while bus.undo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), initial);
        while bus.redo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), hashes.last().unwrap().clone());
    }
}
