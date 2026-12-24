use super::{Row, no, row, yes};
use crate::comparison::{mongodb, sqlite};
use crate::probes;

pub const ROWS: &[Row] = &[
    row(
        "Geospatial",
        "Spatial index",
        yes("`2dsphere`", probes::geo_index),
        yes("R-Tree", sqlite::rtree),
    ),
    row(
        "Geospatial",
        "GeoJSON geometry",
        yes("points, lines and polygons", mongodb::geojson),
        no("`geopoly_json` is not in the build", sqlite::geojson),
    ),
    row(
        "Geospatial",
        "Points inside a rectangle",
        yes("`$geoWithin`", probes::geo_index),
        yes("R-Tree range query", sqlite::rtree),
    ),
    row(
        "Geospatial",
        "Points inside a polygon",
        yes("`$geoWithin`", mongodb::inside_polygon),
        no("`geopoly` is not in the build", sqlite::inside_polygon),
    ),
    row(
        "Geospatial",
        "Shapes that intersect",
        yes("`$geoIntersects`", mongodb::intersects),
        yes("bounding boxes only", sqlite::rtree_overlap),
    ),
    row(
        "Geospatial",
        "Nearest first, within a distance",
        yes("`$near`", mongodb::near),
        no("no math functions to compute a distance", sqlite::distance),
    ),
    row(
        "Geospatial",
        "Distance returned with each result",
        yes("`$geoNear`", mongodb::geo_near),
        no("no math functions to compute a distance", sqlite::distance),
    ),
];
