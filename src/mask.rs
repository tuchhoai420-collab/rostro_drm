use crate::ipc::AvatarState;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub struct ProjectedPoint {
    pub x: f32,
    pub y: f32,
    pub z_cam: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    Classic,
    Macabro,
}

pub struct MaskMesh {
    base_verts: Vec<Vec3>,
    work_verts: Vec<Vec3>,
    mirror: Vec<usize>,
    pupil_radius: f32,
    style: Style,
    pub edges: Vec<(usize, usize, bool)>,
}

impl MaskMesh {
    pub fn new() -> Self {
        Self::with_style(Style::Classic)
    }

    /// Geometry only: the same behavioral state drives either face.
    pub fn configured() -> Self {
        if matches!(std::env::var("ROSTRO_STYLE").as_deref(), Ok("macabro")) {
            Self::with_style(Style::Macabro)
        } else {
            Self::new()
        }
    }

    fn with_style(style: Style) -> Self {
        let mut half_verts: Vec<Vec3> = vec![
            Vec3 {
                x: 0.00,
                y: -0.17,
                z: 0.56,
            },
            Vec3 {
                x: 0.00,
                y: -0.25,
                z: 0.34,
            },
            Vec3 {
                x: 0.00,
                y: -0.29,
                z: 0.17,
            },
            Vec3 {
                x: 0.00,
                y: -0.41,
                z: -0.02,
            },
            Vec3 {
                x: 0.00,
                y: -0.29,
                z: -0.10,
            },
            Vec3 {
                x: 0.00,
                y: -0.28,
                z: -0.215,
            },
            Vec3 {
                x: 0.00,
                y: -0.26,
                z: -0.23,
            },
            Vec3 {
                x: 0.00,
                y: -0.27,
                z: -0.254,
            },
            Vec3 {
                x: 0.00,
                y: -0.29,
                z: -0.45,
            },
            Vec3 {
                x: 0.00,
                y: -0.21,
                z: -0.60,
            },
            Vec3 {
                x: 0.16,
                y: -0.19,
                z: 0.52,
            },
            Vec3 {
                x: 0.13,
                y: -0.25,
                z: 0.32,
            },
            Vec3 {
                x: 0.25,
                y: -0.22,
                z: 0.35,
            },
            Vec3 {
                x: 0.35,
                y: -0.15,
                z: 0.27,
            },
            Vec3 {
                x: 0.10,
                y: -0.23,
                z: 0.16,
            },
            Vec3 {
                x: 0.21,
                y: -0.21,
                z: 0.21,
            },
            Vec3 {
                x: 0.31,
                y: -0.15,
                z: 0.16,
            },
            Vec3 {
                x: 0.21,
                y: -0.23,
                z: 0.10,
            },
            Vec3 {
                x: 0.09,
                y: -0.31,
                z: -0.03,
            },
            Vec3 {
                x: 0.25,
                y: -0.25,
                z: -0.01,
            },
            Vec3 {
                x: 0.17,
                y: -0.25,
                z: -0.220,
            },
            Vec3 {
                x: 0.30,
                y: -0.19,
                z: -0.17,
            },
            Vec3 {
                x: 0.16,
                y: -0.24,
                z: -0.29,
            },
            Vec3 {
                x: 0.17,
                y: -0.22,
                z: -0.44,
            },
            Vec3 {
                x: 0.32,
                y: -0.07,
                z: 0.46,
            },
            Vec3 {
                x: 0.41,
                y: -0.03,
                z: 0.26,
            },
            Vec3 {
                x: 0.42,
                y: -0.04,
                z: 0.03,
            },
            Vec3 {
                x: 0.37,
                y: -0.05,
                z: -0.19,
            },
            Vec3 {
                x: 0.27,
                y: -0.08,
                z: -0.40,
            },
            Vec3 {
                x: 0.12,
                y: -0.11,
                z: -0.55,
            },
            // Contorno interior: labios en reposo, a mitad de camino a la comisura.
            Vec3 {
                x: 0.083,
                y: -0.285,
                z: -0.210,
            },
            Vec3 {
                x: 0.083,
                y: -0.280,
                z: -0.226,
            },
            // Ceja interior, arco y extremo. El punto 35 es la pupila.
            Vec3 {
                x: 0.079,
                y: -0.235,
                z: 0.255,
            },
            Vec3 {
                x: 0.201,
                y: -0.224,
                z: 0.307,
            },
            Vec3 {
                x: 0.332,
                y: -0.161,
                z: 0.252,
            },
            Vec3 {
                x: 0.207,
                y: -0.23,
                z: 0.156,
            },
        ];

        let mut half_edges: Vec<(usize, usize, bool)> = vec![
            (32, 33, true),
            (33, 34, true),
            (0, 10, true),
            (10, 24, true),
            (24, 25, true),
            (25, 26, true),
            (26, 27, true),
            (27, 28, true),
            (28, 29, true),
            (29, 9, true),
            (1, 11, true),
            (11, 12, true),
            (12, 13, true),
            (14, 15, true),
            (15, 16, true),
            (16, 17, true),
            (17, 14, true),
            (1, 2, true),
            (2, 3, true),
            (3, 4, true),
            (3, 18, true),
            (4, 18, true),
            (2, 18, true),
            (5, 30, true),
            (30, 20, true),
            (20, 31, true),
            (31, 6, true),
            (20, 21, true),
            (21, 22, true),
            (22, 7, true),
            (0, 1, false),
            (4, 5, false),
            (7, 8, false),
            (8, 9, false),
            (1, 10, false),
            (10, 11, false),
            (10, 12, false),
            (12, 24, false),
            (13, 24, false),
            (13, 25, false),
            (2, 14, false),
            (11, 14, false),
            (11, 15, false),
            (12, 15, false),
            (13, 15, false),
            (13, 16, false),
            (16, 25, false),
            (14, 18, false),
            (17, 18, false),
            (17, 19, false),
            (16, 19, false),
            (19, 25, false),
            (19, 26, false),
            (18, 19, false),
            (18, 20, false),
            (19, 20, false),
            (19, 21, false),
            (21, 26, false),
            (21, 27, false),
            (6, 22, false),
            (8, 22, false),
            (8, 23, false),
            (22, 23, false),
            (21, 23, false),
            (23, 27, false),
            (23, 28, false),
            (23, 29, false),
            (9, 23, false),
        ];

        if style == Style::Macabro {
            // Keep all the original landmark indices, including the
            // articulated eyes, brows, lips and jaw. Add only static
            // orbital and cheek anatomy around those landmarks.
            half_verts[0].z = 0.68;
            half_verts[10] = Vec3 { x: 0.21, y: -0.20, z: 0.60 };
            half_verts[24] = Vec3 { x: 0.36, y: -0.09, z: 0.49 };
            half_verts[25] = Vec3 { x: 0.43, y: -0.03, z: 0.27 };
            half_verts[26] = Vec3 { x: 0.37, y: 0.015, z: 0.07 };
            half_verts[27] = Vec3 { x: 0.33, y: -0.015, z: -0.19 };
            half_verts[28] = Vec3 { x: 0.235, y: -0.07, z: -0.44 };
            half_verts[29] = Vec3 { x: 0.085, y: -0.12, z: -0.61 };
            half_verts[9].z = -0.665;
            half_verts[8].z = -0.50;
            half_verts[23] = Vec3 { x: 0.14, y: -0.21, z: -0.49 };
            half_verts[21] = Vec3 { x: 0.30, y: -0.10, z: -0.15 };
            // Hollow look: recess eyes and keep the eyebrow ridges forward.
            for index in [14, 15, 16, 17, 35] {
                half_verts[index].y += 0.055;
            }
            half_verts[32] = Vec3 { x: 0.064, y: -0.29, z: 0.235 };
            half_verts[33] = Vec3 { x: 0.19, y: -0.25, z: 0.31 };
            half_verts[34] = Vec3 { x: 0.35, y: -0.19, z: 0.245 };
            half_verts[3].y = -0.44;
            half_verts[18].x = 0.075;
            half_verts[20].x = 0.17;
            // A closed mouth is one straight 3D seam, not stacked lips.
            // The upper/lower landmarks separate only with acoustic opening.
            for index in [5, 6, 7, 20, 30, 31] {
                half_verts[index].y = -0.27;
                half_verts[index].z = -0.23;
            }
            half_edges.retain(|&(a, b, _)| !matches!((a, b), (4, 5) | (7, 8) | (6, 22) | (22, 7)));
            for (a, b, main) in &mut half_edges {
                if matches!((*a, *b), (20, 21) | (21, 22)) {
                    *main = false;
                }
            }
            // 36..43: angular sockets, pronounced cheekbones and temple.
            half_verts.extend([
                Vec3 { x: 0.056, y: -0.27, z: 0.155 },
                Vec3 { x: 0.105, y: -0.24, z: 0.315 },
                Vec3 { x: 0.335, y: -0.18, z: 0.32 },
                Vec3 { x: 0.365, y: -0.13, z: 0.155 },
                Vec3 { x: 0.285, y: -0.26, z: 0.015 },
                Vec3 { x: 0.12, y: -0.29, z: 0.045 },
                Vec3 { x: 0.37, y: -0.08, z: 0.035 },
                Vec3 { x: 0.245, y: -0.095, z: -0.215 },
            ]);
            half_edges.extend([
                (36, 37, true), (37, 38, true), (38, 39, true),
                (39, 40, true), (40, 41, true), (41, 36, true),
                (40, 42, true), (42, 26, true), (42, 43, true),
                (43, 28, true), (43, 21, false), (43, 20, false),
                (36, 14, false), (37, 32, false), (38, 34, false),
                (39, 16, false), (40, 17, false), (41, 18, false),
                (38, 24, false), (39, 25, false), (40, 19, false),
            ]);
        }

        let mut verts = half_verts.clone();
        let mut mirror_map = Vec::with_capacity(half_verts.len());

        for (i, v) in half_verts.iter().enumerate() {
            if v.x.abs() < 1e-6 {
                mirror_map.push(i);
            } else {
                let idx = verts.len();
                verts.push(Vec3 {
                    x: -v.x,
                    y: v.y,
                    z: v.z,
                });
                mirror_map.push(idx);
            }
        }

        let mut edge_map: BTreeMap<(usize, usize), bool> = BTreeMap::new();
        for &(a, b, is_main) in &half_edges {
            let k1 = (a.min(b), a.max(b));
            edge_map
                .entry(k1)
                .and_modify(|m| *m = *m || is_main)
                .or_insert(is_main);

            let ma = mirror_map[a];
            let mb = mirror_map[b];
            let k2 = (ma.min(mb), ma.max(mb));
            edge_map
                .entry(k2)
                .and_modify(|m| *m = *m || is_main)
                .or_insert(is_main);
        }

        let edges = edge_map.into_iter().map(|((a, b), m)| (a, b, m)).collect();
        let work_verts = verts.clone();

        Self {
            base_verts: verts,
            work_verts,
            mirror: mirror_map,
            pupil_radius: 4.0,
            style,
            edges,
        }
    }

    pub fn point_radius(&self, index: usize) -> f32 {
        if index == 35 || index == self.mirror[35] {
            self.pupil_radius
        } else if self.style == Style::Macabro {
            if [5, 6, 7, 20, 30, 31].iter().any(|&i| index == i || index == self.mirror[i]) {
                0.0
            } else {
                1.5
            }
        } else {
            2.2
        }
    }

    #[cfg(test)]
    pub fn update_and_project(
        &mut self,
        width: f32,
        height: f32,
        pose: &AvatarState,
    ) -> Vec<ProjectedPoint> {
        let mut points = Vec::new();
        self.project_into(width, height, pose, &mut points);
        points
    }

    pub fn project_into(&mut self, width: f32, height: f32, pose: &AvatarState, points: &mut Vec<ProjectedPoint>) {
        let AvatarState {
            yaw,
            pitch,
            roll,
            mouth_open,
            mouth_width,
            smile,
            visibility,
            offset_y,
            ..
        } = *pose;
        let camera_dist = 2.40_f32 + (1.0 - visibility) * 1.40;
        let fov = width.min(height) * 0.90;
        let (cy, sy) = (yaw.cos(), yaw.sin());
        let (cx, sx) = (pitch.cos(), pitch.sin());
        let (cz, sz) = (roll.cos(), roll.sin());

        self.work_verts.copy_from_slice(&self.base_verts);

        // Índices de la media cara. El vértice 6 es la línea entre ambos labios.
        let pupil_scale = if self.style == Style::Macabro { 0.58 } else { 1.0 };
        self.pupil_radius = (width.min(height) * 0.008).clamp(3.0, 9.0)
            * pupil_scale * (1.0 - pose.blink);
        let face = &mut self.work_verts;
        // Ambos párpados se encuentran sobre la línea de las comisuras del ojo.
        for side in [1.0, -1.0] {
            let index = |i: usize| if side > 0.0 { i } else { self.mirror[i] };
            let mid = (face[index(14)].z + face[index(16)].z) * 0.5;
            let aperture = (1.0 + pose.lids * 0.52 + side * pose.asymmetry * 0.12).clamp(0.35, 1.7) * (1.0 - pose.blink);
            for i in [15, 17] {
                let lid = &mut face[index(i)];
                lid.z = mid + (lid.z - mid) * aperture;
                let lid_plane = if self.style == Style::Macabro { -0.175 } else { -0.23 };
                lid.y = lid_plane + (lid.y - lid_plane) * (1.0 - pose.blink);
            }
            let pupil = &mut face[index(35)];
            pupil.x += pose.gaze_x * 0.063 * (1.0 - pose.blink);
            pupil.z = mid + pose.gaze_y * 0.032 * aperture;
            let asym = side * pose.asymmetry;
            face[index(32)].z += pose.brow * 0.093 + asym * 0.045;
            face[index(32)].x -= pose.brow.min(0.0).abs() * 0.034;
            face[index(33)].z += pose.brow * 0.059 + asym * 0.065;
            face[index(34)].z += pose.brow * 0.016 + asym * 0.028;
            if self.style == Style::Classic {
                face[index(20)].z -= pose.tension * 0.041;
                face[index(20)].x *= 1.0 - pose.tension * 0.14;
            }
        }
        if self.style == Style::Macabro {
            // The eyes/brows/head carry emotion. Only audio moves the seam:
            // a small upper-lip lift, a larger jaw drop and symmetric width.
            let open = mouth_open.clamp(0.0, 1.0);
            let wide = mouth_width.clamp(0.0, 1.0);
            face[5].z += open * 0.024;
            for i in [6, 7] {
                face[i].z -= open * 0.095;
            }
            for i in [20, self.mirror[20]] {
                face[i].z -= open * 0.025;
                face[i].x *= 1.0 + wide * 0.14 - open * 0.08;
            }
            for i in [30, self.mirror[30]] {
                face[i].z += open * 0.016;
                face[i].x *= 1.0 + wide * 0.14 - open * 0.08;
            }
            for i in [31, self.mirror[31]] {
                face[i].z -= open * 0.079;
                face[i].x *= 1.0 + wide * 0.14 - open * 0.08;
            }
            for i in [8, 9, 22, 23, self.mirror[22], self.mirror[23]] {
                face[i].z -= open * 0.04;
            }
        } else {
        // La tensión se libera al abrir los labios, sin afectar la mandíbula.
        face[5].z -= pose.tension * 0.009;
        face[6].z += pose.tension * 0.005;
        face[5].z += mouth_open * 0.020;
        face[6].z -= mouth_open * 0.089;
        face[7].z -= mouth_open * 0.100;
        face[7].y += mouth_open * 0.020;
        face[8].z -= mouth_open * 0.053;
        face[9].z -= mouth_open * 0.053;
        for corner in [20, self.mirror[20]] {
            face[corner].z += smile * 0.069 - pose.frown * 0.060 - mouth_open * 0.018;
            face[corner].x *= 1.0 + smile * 0.085 + mouth_width * 0.19 - mouth_open * 0.09;
        }
        for i in [30, 31] {
            for lip in [i, self.mirror[i]] {
                face[lip].z += smile * 0.015 - pose.frown * 0.012;
                face[lip].z += mouth_open * if i == 30 { 0.013 } else { -0.071 };
                face[lip].x *= 1.0 + mouth_width * 0.16 - mouth_open * 0.1;
            }
        }
        for jaw in [22, 23] {
            face[jaw].z -= mouth_open * 0.045;
            face[self.mirror[jaw]].z -= mouth_open * 0.045;
        }
        }

        let center_y = height * 0.5 + offset_y * (height * 0.25);

        points.clear();
        points.extend(self.work_verts.iter().map(|v| {
                // Roll (eje Z pantalla / Y local frontal)
                let xr = v.x * cz - v.z * sz;
                let zr = v.x * sz + v.z * cz;
                let yr = v.y;

                // Yaw
                let x1 = xr * cy - yr * sy;
                let y1 = xr * sy + yr * cy;
                let z1 = zr;

                // Pitch
                let y2 = y1 * cx - z1 * sx;
                let z2 = y1 * sx + z1 * cx;

                let z_cam = (camera_dist - y2).max(0.2);
                let scale = fov / z_cam;

                ProjectedPoint {
                    x: width * 0.5 + x1 * scale,
                    y: center_y - z2 * scale,
                    z_cam,
                }
            }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyes_blink_and_look_without_moving_lips() {
        let mut mesh = MaskMesh::new();
        let rest = mesh.update_and_project(800., 600., &AvatarState::default());
        let glance = mesh.update_and_project(
            800.,
            600.,
            &AvatarState {
                gaze_x: 0.9,
                asymmetry: 0.8,
                ..Default::default()
            },
        );
        for i in [35, mesh.mirror[35]] {
            assert!(glance[i].x > rest[i].x);
        }
        assert!(glance[33].y < rest[33].y);
        assert!(glance[mesh.mirror[33]].y > rest[mesh.mirror[33]].y);
        let blink = mesh.update_and_project(
            800.,
            600.,
            &AvatarState {
                blink: 1.,
                ..Default::default()
            },
        );
        assert!((blink[15].y - blink[17].y).abs() < 0.01);
        assert_eq!(blink[7].y, rest[7].y);
    }

    #[test]
    fn lips_move_independently_and_return_to_rest() {
        let mut mesh = MaskMesh::new();
        let mut pose = |open, width, smile| {
            mesh.update_and_project(
                800.,
                600.,
                &AvatarState {
                    mouth_open: open,
                    mouth_width: width,
                    smile,
                    ..Default::default()
                },
            )
        };
        let rest = pose(0., 0., 0.);
        let open = pose(1., 0., 0.);
        let wide = pose(0., 1., 0.);
        let smile = pose(0., 0., 1.);
        let closed = pose(0., 0., 0.);
        assert!(open[5].y < rest[5].y && open[7].y > rest[7].y);
        for i in [20, mesh.mirror[20]] {
            assert!((wide[i].x - 400.).abs() > (rest[i].x - 400.).abs());
            assert!(smile[i].y < rest[i].y);
            assert_eq!(closed[i].x, rest[i].x);
        }
        assert!(open[6].y - open[5].y > rest[6].y - rest[5].y + 15.);
        assert!(open[31].y - open[30].y > rest[31].y - rest[30].y + 10.);
        assert_eq!(closed[7].y, rest[7].y);
        assert_eq!(open[14].y, rest[14].y);
    }
    #[test]
    fn frown_does_not_open_mouth_or_move_eyes() {
        let mut mesh = MaskMesh::new();
        let rest = mesh.update_and_project(800., 600., &AvatarState::default());
        let sad = mesh.update_and_project(800., 600., &AvatarState { frown: 1., ..Default::default() });
        assert!(sad[20].y > rest[20].y);
        assert_eq!(sad[5].y, rest[5].y);
        assert_eq!(sad[35].y, rest[35].y);
    }

    #[test]
    fn macabro_keeps_articulated_landmarks_and_valid_edges() {
        let mut classic = MaskMesh::new();
        let mut mesh = MaskMesh::with_style(Style::Macabro);
        let rest = mesh.update_and_project(800., 600., &AvatarState::default());
        let original = classic.update_and_project(800., 600., &AvatarState::default());
        assert!(rest.len() > original.len());
        assert!(rest[0].y < original[0].y);
        assert!(mesh.edges.iter().all(|&(a, b, _)| a < rest.len() && b < rest.len() && a != b));
        let blink = mesh.update_and_project(800., 600., &AvatarState { blink: 1., ..Default::default() });
        assert!((blink[15].y - blink[17].y).abs() < 0.01);
        assert_eq!(mesh.point_radius(35), 0.0);
        let moved = mesh.update_and_project(800., 600., &AvatarState {
            gaze_x: 0.8, mouth_open: 0.9, ..Default::default()
        });
        assert!(moved[35].x > rest[35].x && moved[7].y > rest[7].y);
        assert_eq!(moved[37].x, rest[37].x);
        assert!(moved.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z_cam.is_finite()));
    }

    #[test]
    fn macabro_mouth_is_a_straight_seam_even_with_emotion() {
        let mut mesh = MaskMesh::with_style(Style::Macabro);
        let closed_pose = AvatarState { smile: 0.9, frown: 0.7, tension: 0.8, ..Default::default() };
        let closed = mesh.update_and_project(800., 600., &closed_pose);
        for i in [5, 6, 7, 20, 30, 31, mesh.mirror[20], mesh.mirror[30], mesh.mirror[31]] {
            assert!((closed[i].y - closed[5].y).abs() < 0.001);
            assert_eq!(mesh.point_radius(i), 0.0);
        }
        let open = mesh.update_and_project(800., 600., &AvatarState {
            mouth_open: 0.8, mouth_width: 0.4, ..Default::default()
        });
        assert!(open[5].y < closed[5].y && open[6].y > closed[6].y);
        assert!(open[6].y - open[5].y > 15.0);
        assert_eq!(open[35].y, closed[35].y);
        let returned = mesh.update_and_project(800., 600., &closed_pose);
        assert_eq!(returned[5].y, returned[31].y);
    }

}
