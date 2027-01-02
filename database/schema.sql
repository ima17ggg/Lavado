IF DB_ID(N'LavadoCamionesDB') IS NULL
BEGIN
    CREATE DATABASE [LavadoCamionesDB];
END
GO

-- ============================================================================
-- 0. Deshabilitar superusuario 'sa' a nivel instancia (A3)
-- ============================================================================
IF EXISTS (SELECT 1 FROM sys.sql_logins WHERE name = N'sa' AND is_disabled = 0)
BEGIN
    ALTER LOGIN [sa] DISABLE;
END
GO

USE [LavadoCamionesDB];
GO

-- ============================================================================
-- 1. Tabla de Encargados (Argon2id + JWT revocable por token_version + Lockout)
-- ============================================================================
IF OBJECT_ID(N'dbo.managers', N'U') IS NULL
BEGIN
    CREATE TABLE dbo.managers (
        id                   NVARCHAR(64)       NOT NULL PRIMARY KEY,
        username             NVARCHAR(100)      NOT NULL UNIQUE,
        password_hash        NVARCHAR(255)      NOT NULL,
        display_name         NVARCHAR(150)      NOT NULL,
        token_version        INT                NOT NULL CONSTRAINT DF_managers_token_version DEFAULT 1,
        must_change_password BIT                NOT NULL CONSTRAINT DF_managers_must_change_pw DEFAULT 1,
        failed_attempts      INT                NOT NULL CONSTRAINT DF_managers_failed_attempts DEFAULT 0,
        locked_until         DATETIMEOFFSET(3)  NULL,
        created_at           DATETIMEOFFSET(3)  NOT NULL DEFAULT SYSDATETIMEOFFSET()
    );
END
GO

IF COL_LENGTH(N'dbo.managers', N'token_version') IS NULL
BEGIN
    ALTER TABLE dbo.managers
        ADD token_version INT NOT NULL CONSTRAINT DF_managers_token_version_mig DEFAULT 1;
END
GO

IF COL_LENGTH(N'dbo.managers', N'must_change_password') IS NULL
BEGIN
    ALTER TABLE dbo.managers
        ADD must_change_password BIT NOT NULL CONSTRAINT DF_managers_must_change_pw_mig DEFAULT 1;
END
GO

IF COL_LENGTH(N'dbo.managers', N'failed_attempts') IS NULL
BEGIN
    ALTER TABLE dbo.managers
        ADD failed_attempts INT NOT NULL CONSTRAINT DF_managers_failed_attempts_mig DEFAULT 0;
END
GO

IF COL_LENGTH(N'dbo.managers', N'locked_until') IS NULL
BEGIN
    ALTER TABLE dbo.managers
        ADD locked_until DATETIMEOFFSET(3) NULL;
END
GO

-- ============================================================================
-- 2. Tabla de Dispositivos de Trabajadores (Llave individual por QR + Revocación)
-- ============================================================================
IF OBJECT_ID(N'dbo.worker_devices', N'U') IS NULL
BEGIN
    CREATE TABLE dbo.worker_devices (
        id           NVARCHAR(64)       NOT NULL PRIMARY KEY,
        device_name  NVARCHAR(120)      NOT NULL,
        key_hash     NVARCHAR(128)      NOT NULL UNIQUE,
        key_prefix   NVARCHAR(24)       NOT NULL,
        revoked      BIT                NOT NULL DEFAULT 0,
        created_by   NVARCHAR(64)       NULL,
        created_at   DATETIMEOFFSET(3)  NOT NULL DEFAULT SYSDATETIMEOFFSET(),
        last_seen_at DATETIMEOFFSET(3)  NULL,
        revoked_at   DATETIMEOFFSET(3)  NULL,
        CONSTRAINT CK_worker_devices_id_len CHECK (LEN(id) = 36),
        CONSTRAINT CK_worker_devices_name_nonempty CHECK (LEN(LTRIM(RTRIM(device_name))) > 0)
    );
END
GO

-- ============================================================================
-- 3. Tabla de Lavados de Camiones (UUID idempotente + trazabilidad device_id)
-- ============================================================================
IF OBJECT_ID(N'dbo.truck_washes', N'U') IS NULL
BEGIN
    CREATE TABLE dbo.truck_washes (
        id            NVARCHAR(64)       NOT NULL PRIMARY KEY,
        truck_number  NVARCHAR(64)       NOT NULL,
        interior_wash BIT                NOT NULL DEFAULT 0,
        status        NVARCHAR(32)       NOT NULL DEFAULT N'IN_PROGRESS',
        device_id     NVARCHAR(64)       NULL,
        created_at    DATETIMEOFFSET(3)  NOT NULL DEFAULT SYSDATETIMEOFFSET(),
        updated_at    DATETIMEOFFSET(3)  NOT NULL DEFAULT SYSDATETIMEOFFSET(),
        completed_at  DATETIMEOFFSET(3)  NULL,
        CONSTRAINT CK_truck_washes_status
            CHECK (status IN (N'IN_PROGRESS', N'COMPLETED'))
    );

    CREATE INDEX IX_truck_washes_updated_at
        ON dbo.truck_washes (updated_at DESC);

    CREATE INDEX IX_truck_washes_status
        ON dbo.truck_washes (status, updated_at DESC);
END
GO

IF COL_LENGTH(N'dbo.truck_washes', N'device_id') IS NULL
BEGIN
    ALTER TABLE dbo.truck_washes ADD device_id NVARCHAR(64) NULL;
END
GO

IF NOT EXISTS (SELECT 1 FROM sys.foreign_keys WHERE name = N'FK_truck_washes_device')
BEGIN
    ALTER TABLE dbo.truck_washes WITH CHECK
        ADD CONSTRAINT FK_truck_washes_device
        FOREIGN KEY (device_id) REFERENCES dbo.worker_devices(id);
END
GO

IF NOT EXISTS (SELECT 1 FROM sys.check_constraints WHERE name = N'CK_truck_washes_id_len')
BEGIN
    ALTER TABLE dbo.truck_washes WITH CHECK
        ADD CONSTRAINT CK_truck_washes_id_len CHECK (LEN(id) = 36);
END
GO

IF NOT EXISTS (SELECT 1 FROM sys.check_constraints WHERE name = N'CK_truck_washes_number_nonempty')
BEGIN
    ALTER TABLE dbo.truck_washes WITH CHECK
        ADD CONSTRAINT CK_truck_washes_number_nonempty CHECK (LEN(LTRIM(RTRIM(truck_number))) > 0);
END
GO

IF NOT EXISTS (
    SELECT 1
    FROM sys.indexes
    WHERE name = N'IX_truck_washes_created_at'
      AND object_id = OBJECT_ID(N'dbo.truck_washes')
)
BEGIN
    CREATE INDEX IX_truck_washes_created_at
        ON dbo.truck_washes (created_at DESC)
        INCLUDE (updated_at, status, truck_number, interior_wash, completed_at, device_id);
END
GO

-- ============================================================================
-- 4. Tabla de Fotografías de Evidencia (Append-Only + trazabilidad device_id)
-- ============================================================================
IF OBJECT_ID(N'dbo.wash_photos', N'U') IS NULL
BEGIN
    CREATE TABLE dbo.wash_photos (
        id          NVARCHAR(64)       NOT NULL PRIMARY KEY,
        wash_id     NVARCHAR(64)       NOT NULL,
        stage       NVARCHAR(16)       NOT NULL,
        file_url    NVARCHAR(500)      NOT NULL,
        device_id   NVARCHAR(64)       NULL,
        created_at  DATETIMEOFFSET(3)  NOT NULL DEFAULT SYSDATETIMEOFFSET(),
        CONSTRAINT FK_wash_photos_wash
            FOREIGN KEY (wash_id) REFERENCES dbo.truck_washes(id) ON DELETE CASCADE,
        CONSTRAINT CK_wash_photos_stage
            CHECK (stage IN (N'BEFORE', N'AFTER'))
    );

    CREATE INDEX IX_wash_photos_wash_stage
        ON dbo.wash_photos (wash_id, stage, created_at ASC);
END
GO

IF COL_LENGTH(N'dbo.wash_photos', N'device_id') IS NULL
BEGIN
    ALTER TABLE dbo.wash_photos ADD device_id NVARCHAR(64) NULL;
END
GO

IF NOT EXISTS (SELECT 1 FROM sys.foreign_keys WHERE name = N'FK_wash_photos_device')
BEGIN
    ALTER TABLE dbo.wash_photos WITH CHECK
        ADD CONSTRAINT FK_wash_photos_device
        FOREIGN KEY (device_id) REFERENCES dbo.worker_devices(id);
END
GO

IF NOT EXISTS (SELECT 1 FROM sys.check_constraints WHERE name = N'CK_wash_photos_id_len')
BEGIN
    ALTER TABLE dbo.wash_photos WITH CHECK
        ADD CONSTRAINT CK_wash_photos_id_len CHECK (LEN(id) = 36);
END
GO

IF NOT EXISTS (SELECT 1 FROM sys.check_constraints WHERE name = N'CK_wash_photos_safe_url')
BEGIN
    ALTER TABLE dbo.wash_photos WITH CHECK
        ADD CONSTRAINT CK_wash_photos_safe_url
        CHECK (file_url LIKE N'/uploads/%' AND file_url NOT LIKE N'%..%');
END
GO

-- ============================================================================
-- 5. Bitácora de Auditoría Inmutable (Append-Only — A5)
-- ============================================================================
IF OBJECT_ID(N'dbo.audit_log', N'U') IS NULL
BEGIN
    CREATE TABLE dbo.audit_log (
        id          BIGINT IDENTITY(1,1) NOT NULL PRIMARY KEY,
        actor_type  NVARCHAR(32)         NOT NULL,
        actor_id    NVARCHAR(100)        NOT NULL,
        action      NVARCHAR(64)         NOT NULL,
        target_id   NVARCHAR(100)        NULL,
        client_ip   NVARCHAR(64)         NOT NULL,
        details     NVARCHAR(500)        NULL,
        created_at  DATETIMEOFFSET(3)    NOT NULL DEFAULT SYSDATETIMEOFFSET(),
        CONSTRAINT CK_audit_log_actor_type
            CHECK (actor_type IN (N'MANAGER', N'WORKER_DEVICE', N'ANONYMOUS', N'SYSTEM'))
    );

    CREATE INDEX IX_audit_log_created_at
        ON dbo.audit_log (created_at DESC);
END
GO

-- ============================================================================
-- 6. Blindaje de Base de Datos: Rol de Menor Privilegio por Columna (M6)
-- ============================================================================
-- Tras el sembrado inicial del encargado:
--   - NO puede hacer INSERT ni DELETE en dbo.managers (imposible crear cuentas admin piratas)
--   - En dbo.managers solo puede hacer UPDATE en columnas de seguridad de sesión/clave
--   - dbo.wash_photos y dbo.audit_log son estrictamente append-only (SELECT + INSERT)
--   - DDL (ALTER/DROP/TRUNCATE) y DELETE bloqueados en todo el esquema
IF DATABASE_PRINCIPAL_ID(N'db_lavado_app_role') IS NULL
BEGIN
    CREATE ROLE [db_lavado_app_role];
END
GO

REVOKE CONTROL, TAKE OWNERSHIP ON SCHEMA::dbo FROM [db_lavado_app_role];
REVOKE INSERT, UPDATE, DELETE ON dbo.managers FROM [db_lavado_app_role];
REVOKE UPDATE, DELETE ON dbo.worker_devices FROM [db_lavado_app_role];

GRANT SELECT ON dbo.managers TO [db_lavado_app_role];
GRANT UPDATE (password_hash, token_version, must_change_password, failed_attempts, locked_until)
    ON dbo.managers TO [db_lavado_app_role];
DENY INSERT, DELETE ON dbo.managers TO [db_lavado_app_role];

GRANT SELECT, INSERT ON dbo.worker_devices TO [db_lavado_app_role];
GRANT UPDATE (revoked, revoked_at, last_seen_at) ON dbo.worker_devices TO [db_lavado_app_role];
DENY DELETE ON dbo.worker_devices TO [db_lavado_app_role];

GRANT SELECT, INSERT, UPDATE ON dbo.truck_washes TO [db_lavado_app_role];
DENY DELETE ON dbo.truck_washes TO [db_lavado_app_role];

GRANT SELECT, INSERT ON dbo.wash_photos TO [db_lavado_app_role];
DENY UPDATE, DELETE ON dbo.wash_photos TO [db_lavado_app_role];

GRANT SELECT, INSERT ON dbo.audit_log TO [db_lavado_app_role];
DENY UPDATE, DELETE ON dbo.audit_log TO [db_lavado_app_role];

DENY ALTER ON SCHEMA::dbo TO [db_lavado_app_role];
GO
