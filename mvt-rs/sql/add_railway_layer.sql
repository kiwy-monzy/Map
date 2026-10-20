-- SQL to add Railway Layer to MVT-RS
-- This inserts a new layer configuration for Tanzania Railways

INSERT INTO layers (
    id, 
    category, 
    geometry, 
    name, 
    alias, 
    description, 
    datasource_type, 
    schema, 
    table_name, 
    fields, 
    published, 
    database_id, 
    groups
) VALUES (
    'railways_tz',
    'cf8cdae0-78e8-490e-84bc-b75a5d1fa625',  -- public category
    'line',
    'Railways Tanzania',
    'railways',
    'Railway lines in Tanzania from OpenStreetMap',
    'sqlite',
    'main',
    'railways',
    'id,name,source',
    1,  -- published = true
    'default',
    '7091390e-5cec-47d7-9d39-4f068d945788'  -- admin group
);

-- Verify the layer was added
SELECT id, name, table_name, geometry, published FROM layers WHERE id = 'railways_tz';
