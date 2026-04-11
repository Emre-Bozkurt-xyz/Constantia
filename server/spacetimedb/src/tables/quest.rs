use crate::types::*;

#[spacetimedb::table(accessor = quest, public)]
pub struct Quest {
    #[primary_key]
    #[auto_inc]
    pub quest_id: u64,
    pub name: String,
    pub description: String,
    pub frequency: Frequency,
    pub start_date: Option<u64>,
    pub end_date: Option<u64>,
}

#[spacetimedb::table(accessor = goal, public)]
pub struct Goal {
    #[primary_key]
    #[auto_inc]
    pub goal_id: u64,
    pub quest_id: u64,
    pub description: String,
    pub size: u32,
}

#[spacetimedb::table(accessor = goal_instance, public)]
pub struct GoalInstance {
    pub goal_id: u64,
    #[index(btree)]
    pub user_id: u64,
    pub progress: u32,
    pub completed: bool,
}


#[spacetimedb::table(accessor = quest_challenger, public)]
pub struct QuestChallenger {
    pub quest_id: u64,
    pub user_id: u64,
    pub completed: bool,
}