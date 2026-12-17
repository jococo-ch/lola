use serde::Deserialize;
use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::path::Path;

#[derive(Deserialize, Debug, Clone)]
pub struct Budget {
    #[serde(rename = "name")]
    _name: String,
    post_groups: HashMap<String, PostGroup>,
    posts: HashMap<String, Post>,
    years: HashMap<String, Year>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct PostGroup {
    #[serde(rename = "name")]
    _name: String,
    sort: i64,
    pub posts: Vec<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Post {
    pub name: String,
    account_codes: Vec<String>,
    pub sort: i64,
    pub factor: i64,
}

#[derive(Deserialize, Debug, Clone)]
struct Year {
    amounts: HashMap<String, f64>,
}

impl Budget {
    /// The post groups in the order defined by their `sort` attribute
    pub fn ordered_groups(&self) -> Vec<&PostGroup> {
        let mut groups: Vec<&PostGroup> = self.post_groups.values().collect();
        groups.sort_by_key(|g| g.sort);
        groups
    }

    /// Get the post by account code
    pub fn get_post_by_account(&self, account: &str) -> Option<&Post> {
        self.posts
            .values()
            .find(|p| p.account_codes.contains(&account.to_string()))
    }

    /// Get the post by its key
    pub fn post(&self, key: &str) -> Option<&Post> {
        self.posts.get(key)
    }

    /// The budget amount of the post with `key` in `year` (0 if not defined)
    pub fn amount(&self, key: &str, year: &str) -> f64 {
        self.years
            .get(year)
            .and_then(|y| y.amounts.get(key))
            .copied()
            .unwrap_or(0.0)
    }

    /// Get the post key and the post by account code
    pub fn get_post_entry_by_account(&self, account: &str) -> Option<(&String, &Post)> {
        self.posts
            .iter()
            .find(|(_, p)| p.account_codes.contains(&account.to_string()))
    }

    fn get_post_key_by_account(&self, account: &str) -> Option<String> {
        self.posts
            .iter()
            .find(|(_, p)| p.account_codes.contains(&account.to_string()))
            .map(|(k, _)| k.clone())
    }

    /// get the amount for the given budget account and year
    pub fn get_budget_amount_by_account(&self, account: &str, year: &str) -> f64 {
        let post_key_option = self.get_post_key_by_account(account);
        if let Some(post_key) = post_key_option {
            let x = self.years.get(year);
            x.and_then(|y| y.amounts.get(&post_key))
                .copied()
                .unwrap_or(-0.0)
        } else {
            -0.0
        }
    }

    /// returns the first account per post
    pub fn get_first_account_per_post(&self) -> Vec<String> {
        self.posts
            .values()
            .filter_map(|post| post.account_codes.first())
            .cloned()
            .collect()
    }
}

pub fn read_budget_config(budget_config_file: &Path) -> Result<Budget, Box<dyn Error>> {
    let toml_str = fs::read_to_string(budget_config_file)?;
    let budget: Budget = toml::from_str(&toml_str)?;
    Ok(budget)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use rstest::rstest;
    use std::path::PathBuf;

    pub fn read_budget_from_samples() -> Budget {
        let file_path = "samples/budget.toml".to_string();
        let config_file = &PathBuf::from(file_path);
        let budget = read_budget_config(config_file);
        let Ok(budget) = budget else {
            panic!("Invalid budget: {budget:#?}");
        };
        budget
    }

    #[rstest]
    fn can_read_from_sample_config_file() {
        let budget = read_budget_from_samples();
        let Some(post) = budget.get_post_by_account("30100") else {
            panic!("Account 30100 not found in budget");
        };
        assert_eq!("Ertrag Restauration", post.name);
    }

    #[rstest]
    fn ordered_groups_follow_sort() {
        let budget = read_budget_from_samples();
        let first_posts: Vec<&str> = budget
            .ordered_groups()
            .iter()
            .map(|g| g.posts[0].as_str())
            .collect();
        assert_eq!(first_posts, vec!["E30", "A40", "A520", "A60A", "EX"]);
    }

    #[rstest]
    fn can_get_dummy_posts() {
        let budget = read_budget_from_samples();
        let accounts = budget.get_first_account_per_post();
        assert_ne!(accounts.len(), 0);
    }
}
