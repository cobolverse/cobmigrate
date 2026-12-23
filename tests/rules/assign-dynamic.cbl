       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       ENVIRONMENT DIVISION.
       INPUT-OUTPUT SECTION.
       FILE-CONTROL.
           SELECT F ASSIGN TO DYNAMIC FILE-PATH
               ORGANIZATION SEQUENTIAL.
       DATA DIVISION.
       FILE SECTION.
       FD F.
       01 F-REC PIC X(10).
       WORKING-STORAGE SECTION.
       01 FILE-PATH PIC X(20) VALUE "probe.dat".
       PROCEDURE DIVISION.
       MAIN-PARA.
           OPEN OUTPUT F
           MOVE "hello" TO F-REC
           WRITE F-REC
           CLOSE F
           MOVE SPACES TO F-REC
           OPEN INPUT F
           READ F AT END DISPLAY "empty" END-READ
           CLOSE F
           DISPLAY F-REC
           STOP RUN.
