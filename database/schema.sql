IF DB_ID(N'LavadoCamionesDB') IS NULL
BEGIN
    CREATE DATABASE [LavadoCamionesDB];
END
GO

USE [LavadoCamionesDB];
GO

-- 1. Encargados (para el login de la app iOS)
IF OBJECT_ID(N'dbo.managers', N'U') IS NULL
BEGIN
    CREATE TABLE dbo.managers (
        id            NVARCHAR(64)       NOT NULL PRIMARY KEY,
        username      NVARCHAR(100)      NOT NULL UNIQUE,
        password_hash NVARCHAR(255)      NOT NULL,
        display_name  NVARCHAR(150)      NOT NULL,
        created_at    DATETIMEOFFSET(3)  NOT NULL DEFAULT SYSDATETIMEOFFSET()
    );
END
GO

-- 2. Lavados de camiones (ID UUID generado en Android para sincronización offline idempotente)
IF OBJECT_ID(N'dbo.truck_washes', N'U') IS NULL
BEGIN
    CREATE TABLE dbo.truck_washes (
        id            NVARCHAR(64)       NOT NULL PRIMARY KEY,
        truck_number  NVARCHAR(64)       NOT NULL,
        interior_wash BIT                NOT NULL DEFAULT 0,
        status        NVARCHAR(32)       NOT NULL DEFAULT N'IN_PROGRESS',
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

-- Índice para consultas por rango de fecha local (created_at >= @inicio AND created_at < @fin)
IF NOT EXISTS (
    SELECT 1
    FROM sys.indexes
    WHERE name = N'IX_truck_washes_created_at'
      AND object_id = OBJECT_ID(N'dbo.truck_washes')
)
BEGIN
    CREATE INDEX IX_truck_washes_created_at
        ON dbo.truck_washes (created_at DESC)
        INCLUDE (updated_at, status, truck_number, interior_wash, completed_at);
END
GO

-- 3. Fotos de evidencia (BEFORE = Antes, AFTER = Después)
IF OBJECT_ID(N'dbo.wash_photos', N'U') IS NULL
BEGIN
    CREATE TABLE dbo.wash_photos (
        id          NVARCHAR(64)       NOT NULL PRIMARY KEY,
        wash_id     NVARCHAR(64)       NOT NULL,
        stage       NVARCHAR(16)       NOT NULL,
        file_url    NVARCHAR(500)      NOT NULL,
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