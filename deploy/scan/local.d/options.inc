max_message = 60M;
# Allow the ClamAV request and its retry to finish. Never accept a partial scan.
task_timeout = 35s;
soft_reject_on_timeout = true;
dns {
  timeout = 2s;
  retransmits = 2;
}
