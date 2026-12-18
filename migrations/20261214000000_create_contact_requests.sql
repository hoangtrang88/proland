CREATE TABLE public.contact_requests (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    property_id text,
    name text CHECK (name IS NULL OR char_length(name) <= 100),
    contact_method text NOT NULL CHECK (contact_method IN ('phone', 'zalo', 'email')),
    contact_value text NOT NULL CHECK (
        char_length(btrim(contact_value)) BETWEEN 1 AND 200
    ),
    message text NOT NULL CHECK (
        char_length(btrim(message)) BETWEEN 1 AND 2000
    ),
    consent boolean NOT NULL CHECK (consent IS TRUE),
    created_at timestamptz NOT NULL DEFAULT now()
);

ALTER TABLE public.contact_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.contact_requests FORCE ROW LEVEL SECURITY;

REVOKE ALL ON TABLE public.contact_requests FROM PUBLIC;
REVOKE ALL ON SEQUENCE public.contact_requests_id_seq FROM PUBLIC;

DO $revoke_api_roles$
DECLARE
    api_role text;
BEGIN
    FOREACH api_role IN ARRAY ARRAY['anon', 'authenticated', 'service_role']
    LOOP
        IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = api_role) THEN
            EXECUTE format(
                'REVOKE ALL ON TABLE public.contact_requests FROM %I',
                api_role
            );
            EXECUTE format(
                'REVOKE ALL ON SEQUENCE public.contact_requests_id_seq FROM %I',
                api_role
            );
        END IF;
    END LOOP;
END
$revoke_api_roles$;

GRANT USAGE ON SCHEMA public TO proland_runtime;
GRANT INSERT ON TABLE public.contact_requests TO proland_runtime;
GRANT USAGE ON SEQUENCE public.contact_requests_id_seq TO proland_runtime;

CREATE POLICY contact_requests_api_insert
    ON public.contact_requests
    FOR INSERT
    TO proland_runtime
    WITH CHECK (consent IS TRUE);
