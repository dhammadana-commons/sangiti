-- 0008: the filing job (secret key = service_role) reads reports and marks them filed.
-- 0007 revoked everything from the API roles; on this project service_role has no
-- default grant on new tables either, so give it exactly what the job needs.
grant select on public.reports to service_role;
grant update (filed_at, issue_url) on public.reports to service_role;
