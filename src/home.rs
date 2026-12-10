use crate::Wenku8;
use aidoku::imports::error::AidokuError;
use aidoku::{Home, HomeComponent, HomeComponentValue, HomeLayout, Link, LinkValue,
    Listing, ListingProvider, Result, alloc::{vec, Vec, string::ToString}};

fn listing(id: &str, name: &str) -> Listing {
    Listing { id: id.to_string(), name: name.to_string(), ..Default::default() }
}

impl Home for Wenku8 {
    fn get_home(&self) -> Result<HomeLayout> {
        let shortcuts = [("all", "全部轻小说"), ("heat", "热度排名"), ("postdate", "最新入库"), ("anime", "动画化作品")];
        let mut components = vec![HomeComponent {
            title: Some("发现轻小说".into()),
            value: HomeComponentValue::Links(shortcuts.iter().map(|(id, name)| Link {
                title: (*name).into(), value: Some(LinkValue::Listing(listing(id, name))), ..Default::default()
            }).collect()), ..Default::default()
        }];
        // Three bounded, sequential requests: preserve the site's rate limits.
        // A failed section keeps its listing entry and doesn't hide other sections.
        for (id, name) in [("lastupdate", "最近更新"), ("monthvisit", "本月热门"), ("completed", "完结精选")] {
            let target = listing(id, name);
            let component = match self.get_manga_list(target.clone(), 1) {
                Ok(page) => HomeComponent {
                    title: Some(name.into()),
                    value: HomeComponentValue::Scroller {
                        entries: page.entries.into_iter().take(12).map(Link::from).collect::<Vec<_>>(),
                        listing: Some(target),
                    }, ..Default::default()
                },
                Err(error) => HomeComponent {
                    title: Some(name.into()), subtitle: Some(match error {
                        AidokuError::Message(message) => message,
                        _ => "暂时无法加载，请打开分类重试".into(),
                    }),
                    value: HomeComponentValue::Links(vec![Link {
                        title: "打开分类重试".into(), value: Some(LinkValue::Listing(target)), ..Default::default()
                    }]),
                },
            };
            components.push(component);
        }
        Ok(HomeLayout { components })
    }
}
