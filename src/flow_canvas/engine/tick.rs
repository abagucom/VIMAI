use super::super::card::CardStatus;
use super::AgentFlowCanvas;

impl AgentFlowCanvas {
    pub fn tick(&mut self) {
        self.tick_with_reduced_motion(false);
    }

    /// Advances active pipeline logic, pausing visual pulse animations when `reduced_motion` is true (WCAG 2.2.2/2.3.3).
    pub fn tick_with_reduced_motion(&mut self, reduced_motion: bool) {
        if !reduced_motion {
            self.anim_tick = self.anim_tick.wrapping_add(1);
        }

        if !self.is_running {
            Self::tick_idle_cards(&mut self.cards);
            return;
        }

        if self.cards.iter().any(|c| c.id == "spec") {
            self.step_progress = self.step_progress.saturating_add(25);
            let progress = self.step_progress;

            match self.execution_step {
                0 => {
                    if let Some(spec) = self.get_card_mut("spec") {
                        spec.status = CardStatus::Running { progress };
                    }
                    for e in &mut self.edges {
                        if e.from_id == "spec" {
                            e.active = true;
                        }
                    }
                    if self.step_progress >= 100 {
                        if let Some(spec) = self.get_card_mut("spec") {
                            spec.status = CardStatus::Complete;
                        }
                        self.step_progress = 0;
                        self.execution_step = 1;
                    }
                }
                1 => {
                    for id in &["code_impl", "unit_tests", "sec_audit"] {
                        if let Some(c) = self.get_card_mut(id) {
                            c.status = CardStatus::Running { progress };
                        }
                    }
                    for e in &mut self.edges {
                        if e.to_id == "completeness" {
                            e.active = true;
                        }
                    }
                    if self.step_progress >= 100 {
                        for id in &["code_impl", "unit_tests", "sec_audit"] {
                            if let Some(c) = self.get_card_mut(id) {
                                c.status = CardStatus::Complete;
                            }
                        }
                        self.step_progress = 0;
                        self.execution_step = 2;
                    }
                }
                2 => {
                    if let Some(gate) = self.get_card_mut("completeness") {
                        gate.status = CardStatus::Running { progress };
                    }
                    for e in &mut self.edges {
                        if e.from_id == "completeness" {
                            e.active = true;
                        }
                    }
                    if self.step_progress >= 100 {
                        if let Some(gate) = self.get_card_mut("completeness") {
                            gate.status = CardStatus::Complete;
                        }
                        self.step_progress = 0;
                        self.execution_step = 3;
                    }
                }
                3 => {
                    if let Some(report) = self.get_card_mut("mock_audit") {
                        report.status = CardStatus::Running { progress };
                    }
                    if self.step_progress >= 100 {
                        if let Some(report) = self.get_card_mut("mock_audit") {
                            report.status = CardStatus::Complete;
                        }
                        self.is_running = false;
                        self.execution_step = 4;
                    }
                }
                _ => {
                    for c in &mut self.cards {
                        c.status = CardStatus::Complete;
                    }
                    self.is_running = false;
                }
            }
        } else if !Self::tick_custom_dag(&mut self.cards, &mut self.edges, &mut self.step_progress) {
            self.is_running = false;
        }
    }
}
