# PostgreSQL Setup Guide

## Prerequisites

1. Install PostgreSQL on your system
2. Install the `diesel_cli` with PostgreSQL support:
   ```bash
   cargo install diesel_cli --no-default-features --features postgres
   ```

## Database Setup

1. **Create the database:**
   ```sql
   CREATE DATABASE bolt_rust;
   CREATE DATABASE bolt_rust_dev;
   CREATE DATABASE bolt_rust_test;
   ```

2. **Set up your environment variables:**
   Create a `.env` file in the project root:
   ```env
   DATABASE_URL=postgres://username:password@localhost:5432/bolt_rust
   BOLT_AUTH_USERNAME=uid_247899280
   BOLT_DEVICE_UUID=F4669DCE-9F61-480A-9C02-345F12A78C32
   ```

3. **Run the migrations:**
   ```bash
   diesel migration run
   ```

## Configuration Changes Made

### Cargo.toml
- Changed diesel features from `["r2d2", "sqlite"]` to `["r2d2", "postgres"]`

### diesel.toml
- Added PostgreSQL database URLs for different environments

### src/lib.rs
- Changed from `SqliteConnection` to `PgConnection`
- Updated all database function signatures

### src/schema.rs
- Updated data types to PostgreSQL equivalents:
  - `Text` → `Varchar`
  - `Float` → `Double`
  - `Nullable<Text>` → `Varchar`

### migrations/
- Updated SQL syntax for PostgreSQL
- Added performance indexes

## Benefits of PostgreSQL

1. **Better performance** for concurrent operations
2. **Advanced data types** and indexing options
3. **Better scalability** for production use
4. **ACID compliance** and transaction support
5. **Spatial data support** (PostGIS extension available)

## Troubleshooting

If you encounter connection issues:
1. Ensure PostgreSQL is running
2. Check your connection string format
3. Verify database exists and user has proper permissions
4. Make sure the port (default 5432) is accessible

