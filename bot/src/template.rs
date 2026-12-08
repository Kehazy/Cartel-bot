//! Remplacement des variables dans les messages personnalisés.
//! Variables : {user} {user.name} {user.id} {user.tag} {server} {member_count} {boost_count} {boost_level} {level} {count}

#[derive(Default, Clone)]
pub struct Vars {
    pub user_id: u64,
    pub user_name: String,
    pub user_tag: String,
    pub server: String,
    pub member_count: u64,
    pub boost_count: u64,
    pub boost_level: u8,
    pub level: i64,
}

pub fn render(template: &str, v: &Vars) -> String {
    let mut out = template
        .replace("{user.name}", &v.user_name)
        .replace("{user.id}", &v.user_id.to_string())
        .replace("{user.tag}", &v.user_tag)
        .replace("{server}", &v.server)
        .replace("{member_count}", &v.member_count.to_string())
        .replace("{count}", &v.member_count.to_string())
        .replace("{boost_count}", &v.boost_count.to_string())
        .replace("{boost_level}", &v.boost_level.to_string())
        .replace("{level}", &v.level.to_string());
    if v.user_id != 0 {
        out = out.replace("{user}", &format!("<@{}>", v.user_id));
    } else {
        out = out.replace("{user}", &v.user_name);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders() {
        let v = Vars { user_id: 42, user_name: "Neo".into(), server: "Matrix".into(), member_count: 10, ..Default::default() };
        assert_eq!(render("Salut {user} ({user.name}) sur {server} #{member_count}", &v), "Salut <@42> (Neo) sur Matrix #10");
    }
}
