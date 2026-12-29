#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NavisionEntity {
    UnitOfMeasures,
    ProductCategories,
    StockKeepingUnits,
    ProductionBomHeaders,
    ProductionBomVersions,
    ProductionBomLines,
    ProductionPlans,
    ProductionOrderComponents,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    Text,
    Int32,
}

#[derive(Debug, Clone, Copy)]
pub struct FilterColumn {
    pub param: &'static str,
    pub column: &'static str,
    pub kind: FilterKind,
}

#[derive(Debug, Clone, Copy)]
pub struct EntityDefinition {
    pub entity: NavisionEntity,
    pub name: &'static str,
    pub table_suffix: &'static str,
    pub columns: &'static [&'static str],
    pub filterable_columns: &'static [FilterColumn],
    pub enriches_bom_item_links: bool,
}

const ALL_ENTITIES: &[NavisionEntity] = &[
    NavisionEntity::UnitOfMeasures,
    NavisionEntity::ProductCategories,
    NavisionEntity::StockKeepingUnits,
    NavisionEntity::ProductionBomHeaders,
    NavisionEntity::ProductionBomVersions,
    NavisionEntity::ProductionBomLines,
    NavisionEntity::ProductionPlans,
    NavisionEntity::ProductionOrderComponents,
];

const NO_FILTERS: &[FilterColumn] = &[];

const COMPONENT_FILTERS: &[FilterColumn] = &[
    FilterColumn {
        param: "reference_number",
        column: "Prod_ Order No_",
        kind: FilterKind::Text,
    },
    FilterColumn {
        param: "line_number",
        column: "Prod_ Order Line No_",
        kind: FilterKind::Int32,
    },
];

impl NavisionEntity {
    pub const fn all() -> &'static [Self] {
        ALL_ENTITIES
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        match slug {
            "unit_of_measures" => Some(Self::UnitOfMeasures),
            "product_categories" => Some(Self::ProductCategories),
            "stock_keeping_units" => Some(Self::StockKeepingUnits),
            "production_bom_headers" => Some(Self::ProductionBomHeaders),
            "production_bom_versions" => Some(Self::ProductionBomVersions),
            "production_bom_lines" => Some(Self::ProductionBomLines),
            "production_plans" => Some(Self::ProductionPlans),
            "production_order_components" => Some(Self::ProductionOrderComponents),
            _ => None,
        }
    }

    pub const fn definition(self) -> EntityDefinition {
        match self {
            Self::UnitOfMeasures => EntityDefinition {
                entity: self,
                name: "unit_of_measures",
                table_suffix: "Unit of Measure",
                columns: &["Code", "Description"],
                filterable_columns: NO_FILTERS,
                enriches_bom_item_links: false,
            },
            Self::ProductCategories => EntityDefinition {
                entity: self,
                name: "product_categories",
                table_suffix: "Item Category",
                columns: &["Code", "Description"],
                filterable_columns: NO_FILTERS,
                enriches_bom_item_links: false,
            },
            Self::StockKeepingUnits => EntityDefinition {
                entity: self,
                name: "stock_keeping_units",
                table_suffix: "Item",
                columns: &[
                    "No_",
                    "Description",
                    "Description 2",
                    "Item Category Code",
                    "Production BOM No_",
                ],
                filterable_columns: NO_FILTERS,
                enriches_bom_item_links: false,
            },
            Self::ProductionBomHeaders => EntityDefinition {
                entity: self,
                name: "production_bom_headers",
                table_suffix: "Production BOM Header",
                columns: &["No_", "Description", "Description 2", "Status"],
                filterable_columns: NO_FILTERS,
                enriches_bom_item_links: true,
            },
            Self::ProductionBomVersions => EntityDefinition {
                entity: self,
                name: "production_bom_versions",
                table_suffix: "Production BOM Version",
                columns: &[
                    "Production BOM No_",
                    "Version Code",
                    "Description",
                    "Starting Date",
                    "Unit of Measure Code",
                    "Last Date Modified",
                    "Status",
                ],
                filterable_columns: NO_FILTERS,
                enriches_bom_item_links: false,
            },
            Self::ProductionBomLines => EntityDefinition {
                entity: self,
                name: "production_bom_lines",
                table_suffix: "Production BOM Line",
                columns: &[
                    "Production BOM No_",
                    "Version Code",
                    "Line No_",
                    "No_",
                    "Unit of Measure Code",
                    "Quantity per",
                ],
                filterable_columns: NO_FILTERS,
                enriches_bom_item_links: false,
            },
            Self::ProductionPlans => EntityDefinition {
                entity: self,
                name: "production_plans",
                table_suffix: "Prod_ Order Line",
                columns: &[
                    "Prod_ Order No_",
                    "Line No_",
                    "Item No_",
                    "Starting Date",
                    "Ending Date",
                    "Quantity",
                    "Status",
                    "Production BOM No_",
                    "Production BOM Version Code",
                ],
                filterable_columns: NO_FILTERS,
                enriches_bom_item_links: false,
            },
            Self::ProductionOrderComponents => EntityDefinition {
                entity: self,
                name: "production_order_components",
                table_suffix: "Prod_ Order Component",
                columns: &[
                    "Status",
                    "Prod_ Order No_",
                    "Prod_ Order Line No_",
                    "Line No_",
                    "Item No_",
                    "Unit of Measure Code",
                    "Quantity",
                    "Position",
                    "Remaining Quantity",
                    "Location Code",
                    "Bin Code",
                    "Due Date-Time",
                    "Qty_ Picked",
                    "Completely Picked",
                ],
                filterable_columns: COMPONENT_FILTERS,
                enriches_bom_item_links: false,
            },
        }
    }
}
