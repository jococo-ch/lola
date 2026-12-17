use serde::Deserialize;
use std::collections::{HashMap, HashSet};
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
    pub header: Option<String>,
    pub footer: Option<String>,
    pub posts: Vec<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Post {
    pub name: String,
    account_codes: Vec<String>,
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
}

impl Budget {
    /// Parses and validates the budget configuration in TOML format
    pub fn from_toml(toml_str: &str) -> Result<Budget, Box<dyn Error>> {
        let budget: Budget = toml::from_str(toml_str)?;
        budget.validate()?;
        Ok(budget)
    }

    /// Validates the consistency of post groups and posts
    fn validate(&self) -> Result<(), String> {
        self.validate_groups()?;
        self.validate_posts_are_grouped_once()?;
        self.validate_accounts_are_assigned_once()
    }

    /// Groups only refer to known posts; posts of a group with footer share their factor,
    /// as the total of such a group is added or subtracted according to the factor.
    fn validate_groups(&self) -> Result<(), String> {
        for (group_key, group) in &self.post_groups {
            if let Some(unknown) = group.posts.iter().find(|p| !self.posts.contains_key(*p)) {
                return Err(format!(
                    "Post group {group_key} refers to unknown post {unknown}"
                ));
            }
            let factors: HashSet<i64> = group
                .posts
                .iter()
                .filter_map(|p| self.posts.get(p))
                .map(|p| p.factor)
                .collect();
            if group.footer.is_some() && factors.len() > 1 {
                return Err(format!(
                    "Posts of post group {group_key} must have the same factor as it has a footer"
                ));
            }
        }
        Ok(())
    }

    /// Every post is part of exactly one group
    fn validate_posts_are_grouped_once(&self) -> Result<(), String> {
        for post_key in self.posts.keys() {
            let count = self
                .post_groups
                .values()
                .flat_map(|g| &g.posts)
                .filter(|p| *p == post_key)
                .count();
            if count != 1 {
                return Err(format!(
                    "Post {post_key} must be part of exactly one post group, but is part of {count}"
                ));
            }
        }
        Ok(())
    }

    /// Every account is assigned to at most one post
    fn validate_accounts_are_assigned_once(&self) -> Result<(), String> {
        let mut accounts = HashSet::new();
        for account in self.posts.values().flat_map(|p| &p.account_codes) {
            if !accounts.insert(account) {
                return Err(format!(
                    "Account {account} is assigned to more than one post"
                ));
            }
        }
        Ok(())
    }
}

pub fn read_budget_config(budget_config_file: &Path) -> Result<Budget, Box<dyn Error>> {
    let toml_str = fs::read_to_string(budget_config_file)?;
    Budget::from_toml(&toml_str)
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
        let Some((_, post)) = budget.get_post_entry_by_account("30100") else {
            panic!("Account 30100 not found in budget");
        };
        assert_eq!("Ertrag Restauration", post.name);
    }

    const POST_E30: &str = r#"
[posts.E30]
name = "Ertrag Restauration"
factor = -1
account_codes = ["30100"]
"#;

    fn budget_toml(groups: &str, posts: &str) -> String {
        format!("name = \"Test\"\n[post_groups]\n{groups}\n[posts]\n{posts}\n[years]\n")
    }

    fn validation_error(toml: &str) -> String {
        Budget::from_toml(toml)
            .expect_err("budget should be invalid")
            .to_string()
    }

    #[test]
    fn group_referring_to_an_unknown_post_is_invalid() {
        let toml = budget_toml(
            "[post_groups.revenue]\nsort = 1\nname = \"Ertrag\"\nposts = [\"E30\", \"E99\"]\n",
            POST_E30,
        );
        assert_eq!(
            validation_error(&toml),
            "Post group revenue refers to unknown post E99"
        );
    }

    const POST_E31: &str = r#"
[posts.E31]
name = "Ertrag Vermietungen"
factor = -1
account_codes = ["31000"]
"#;

    #[rstest]
    #[case::in_no_group(
        "[post_groups.revenue]\nsort = 1\nname = \"Ertrag\"\nposts = [\"E30\"]\n",
        "Post E31 must be part of exactly one post group, but is part of 0"
    )]
    #[case::in_two_groups(
        "[post_groups.revenue]\nsort = 1\nname = \"Ertrag\"\nposts = [\"E30\", \"E31\"]\n\
         [post_groups.extra]\nsort = 2\nname = \"Extra\"\nposts = [\"E31\"]\n",
        "Post E31 must be part of exactly one post group, but is part of 2"
    )]
    fn post_must_be_part_of_exactly_one_group(#[case] groups: &str, #[case] expected: &str) {
        let toml = budget_toml(groups, &format!("{POST_E30}{POST_E31}"));
        assert_eq!(validation_error(&toml), expected);
    }

    #[test]
    fn account_assigned_to_more_than_one_post_is_invalid() {
        let post_e31_with_30100 = POST_E31.replace(r#"["31000"]"#, r#"["31000", "30100"]"#);
        let toml = budget_toml(
            "[post_groups.revenue]\nsort = 1\nname = \"Ertrag\"\nposts = [\"E30\", \"E31\"]\n",
            &format!("{POST_E30}{post_e31_with_30100}"),
        );
        assert_eq!(
            validation_error(&toml),
            "Account 30100 is assigned to more than one post"
        );
    }

    #[test]
    fn posts_of_a_group_with_footer_and_different_factors_are_invalid() {
        let cost_post_e31 = POST_E31.replace("factor = -1", "factor = 1");
        let toml = budget_toml(
            "[post_groups.revenue]\nsort = 1\nname = \"Ertrag\"\nfooter = \"Total Ertrag\"\n\
             posts = [\"E30\", \"E31\"]\n",
            &format!("{POST_E30}{cost_post_e31}"),
        );
        assert_eq!(
            validation_error(&toml),
            "Posts of post group revenue must have the same factor as it has a footer"
        );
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
}
