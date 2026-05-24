#[func]
fn subscribe_global(&mut self) -> bool {
    self.subscribe_global_slot()
}

#[func]
fn subscribe_presence_instance(&mut self, instance_id: i64) -> bool {
    if instance_id < 0 {
        send_subscription_error(
            &self.core.sender(),
            "presence".to_string(),
            "instance_id must be non-negative.".to_string(),
        );
        return false;
    }

    self.subscribe_instance_slot("presence", instance_id as u64)
}

#[func]
fn subscribe_world_instance(&mut self, instance_id: i64) -> bool {
    if instance_id < 0 {
        send_subscription_error(
            &self.core.sender(),
            "world_instance".to_string(),
            "instance_id must be non-negative.".to_string(),
        );
        return false;
    }

    self.subscribe_instance_slot("world_instance", instance_id as u64)
}

#[func]
fn unsubscribe_slot(&mut self, slot: GString) -> bool {
    let slot = slot.to_string();
    if slot.trim().is_empty() {
        send_subscription_error(
            &self.core.sender(),
            String::new(),
            "slot cannot be empty.".to_string(),
        );
        return false;
    }

    self.unsubscribe_slot_internal(slot.trim())
}

#[func]
fn unsubscribe_presence_instance(&mut self) -> bool {
    self.unsubscribe_slot_internal("presence")
}

#[func]
fn unsubscribe_world_instance(&mut self) -> bool {
    self.unsubscribe_slot_internal("world_instance")
}

#[func]
fn unsubscribe_all_subscriptions(&mut self) -> bool {
    self.unsubscribe_all_slots()
}

#[func]
fn active_subscription_slots(&self) -> Array<GString> {
    let mut out = Array::<GString>::new();
    for slot in self.subscriptions.keys() {
        out.push(&GString::from(slot.as_str()));
    }
    out
}
