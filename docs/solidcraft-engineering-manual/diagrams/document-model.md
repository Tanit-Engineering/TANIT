# Document & Data Model Entity Relationship Diagram

```mermaid
erDiagram
    DOCUMENT ||--|{ USER_PARAM : contains
    DOCUMENT ||--|{ FEATURE : contains
    DOCUMENT ||--|{ BODY : owns
    DOCUMENT ||--|{ OCCURRENCE : structures
    DOCUMENT ||--|| METADATA : metadata

    USER_PARAM {
        string name
        Expr expression
        float value
        string unit
    }

    FEATURE {
        FeatureId id
        FeatureName name
        FeatureKind kind
        bool suppressed
        ParamRow parameters
    }

    BODY {
        BodyId id
        BodyName name
        BodyKind kind
        Brep record
        Mesh display_mesh
    }

    OCCURRENCE {
        OccurrenceId id
        string name
        Mat transform_matrix
        OccurrenceId parent_id
    }

    FEATURE ||--o{ BODY : generates
    FEATURE }|--|{ USER_PARAM : references
    BODY ||--o{ OCCURRENCE : instantiated_in
```
