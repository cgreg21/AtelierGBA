use crate::{layers, scene::text};
use serde_json::Value;

pub type Coord = (usize, usize);

fn cells(a: Coord, b: Coord) -> impl Iterator<Item = Coord> {
    (a.1.min(b.1)..=a.1.max(b.1)).flat_map(move |y| (a.0.min(b.0)..=a.0.max(b.0)).map(move |x| (x, y)))
}
fn flood(map: &mut [Value], size: Coord, at: Coord, tile: Value) {
    let old = map[layers::index(size, at.0, at.1)].clone();
    if old == tile {
        return;
    }
    let mut stack = vec![at];
    while let Some((x, y)) = stack.pop() {
        if x >= size.0 || y >= size.1 {
            continue;
        }
        let i = layers::index(size, x, y);
        if map[i] != old {
            continue;
        }
        map[i] = tile.clone();
        stack.extend([(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)]);
    }
}

pub struct Brush<'a> {
    pub tool: u32,
    pub terrain: &'a str,
    pub sprite: &'a str,
    pub collision: u32,
    pub stamp: &'a [Vec<Value>],
}

impl Brush<'_> {
    pub fn paint(
        &self,
        data: &mut Value,
        scene: &str,
        node: &str,
        size: Coord,
        a: Coord,
        b: Coord,
        erase: bool,
    ) -> Result<(), String> {
        let set_name = data["scene"][scene][node]["tileset"].as_str().unwrap_or("").to_owned();
        let mut others = Vec::new();
        let masks = if self.tool == 5 {
            let set = &data["tilesets"][&set_name];
            let selected = self.terrain;
            let active = crate::tileset::terrains(set)
                .find(|(id, _)| *id == selected)
                .or_else(|| crate::tileset::terrains(set).next());
            if let Some((id, masks)) = active {
                crate::tileset::validate(data, set)?;
                others = crate::tileset::terrains(set)
                    .filter(|(key, _)| *key != id)
                    .filter_map(|(_, m)| m.as_array().cloned())
                    .collect();
                masks.as_array().cloned()
            } else {
                return Err("Configurez un terrain avant de peindre les raccords".into());
            }
        } else {
            None
        };
        let node = &mut data["scene"][scene][node];
        let terrain = !matches!(text(node, "layer"), "fond" | "avant");
        let Some(map) = node["tiles"].as_array_mut() else {
            return Err("Carte sans tuiles".into());
        };
        let mut tile = self.sprite.to_owned();
        if let Some(masks) = &masks {
            tile = masks[0].as_str().unwrap_or("").to_owned();
        }
        if erase {
            tile.clear()
        } else if terrain && !tile.is_empty() && self.collision != 0 {
            tile.insert(0, if self.collision == 1 { '!' } else { '^' });
        }
        if map.len() < size.0 * size.1 {
            map.resize(size.0 * size.1, Value::from(""))
        }
        match self.tool {
            1 => flood(map, size, a, tile.into()),
            4 => {
                for (dy, line) in self.stamp.iter().enumerate() {
                    for (dx, value) in line.iter().enumerate() {
                        if a.0 + dx < size.0 && a.1 + dy < size.1 {
                            map[layers::index(size, a.0 + dx, a.1 + dy)] =
                                if erase { Value::from("") } else { value.clone() };
                        }
                    }
                }
            }
            _ => {
                for (x, y) in cells(a, b) {
                    map[layers::index(size, x, y)] = tile.clone().into();
                }
            }
        }
        if let Some(masks) = masks {
            for cell in cells(a, b) {
                crate::tileset::connect(map, size, cell, &masks);
                for other in &others {
                    crate::tileset::connect(map, size, cell, other);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raccord() {
        let mut map = vec![Value::from(""); 150];
        let masks = (0..16).map(|i| Value::from(format!("lac_{i}"))).collect::<Vec<_>>();
        map[0] = "!lac_0".into();
        map[1] = "lac_0".into();
        map[15] = "lac_0".into();
        crate::tileset::connect(&mut map, (15, 10), (0, 0), &masks);
        assert_eq!(map[0], "!lac_6");
        assert_eq!(map[1], "lac_8");
        assert_eq!(map[15], "lac_1");
        map[0] = "".into();
        crate::tileset::connect(&mut map, (15, 10), (0, 0), &masks);
        assert_eq!(map[1], "lac_0");
    }
    #[test]
    fn flood_across_pages() {
        let mut map = vec![Value::from("a"); 600];
        for y in 0..20 {
            map[layers::tile_index(16, y)] = "!a".into();
        }
        flood(&mut map, (30, 20), (14, 9), "b".into());
        assert_eq!(map[layers::tile_index(15, 10)], "b");
        assert_eq!(map[layers::tile_index(16, 3)], "!a");
        assert_eq!(map[layers::tile_index(17, 10)], "a");
        assert_eq!(map.iter().filter(|v| **v == "b").count(), 320);
        assert_eq!(cells((17, 11), (14, 9)).count(), 12);
    }
}
